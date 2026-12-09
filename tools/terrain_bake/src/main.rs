//! Terrain baker CLI (see the crate doc in `lib.rs`).
//!
//! ```text
//! cargo run -p terrain_bake -- generate-test            # assets/Regions/TestRegion/terrain/*
//! cargo run -p terrain_bake -- bake <Region>            # from terrain/source/heightmap_src.png
//! cargo run -p terrain_bake -- bake <Region> --paths --water   # + planned road / river steps
//! cargo run -p terrain_bake --release -- generate-verdant  # procedural Verdant Valley source + bake
//! ```

use std::process::ExitCode;
use std::time::Instant;

use terrain_bake::pipeline::{BakePaths, ModifierRequest, bake};
use terrain_bake::{BakeReport, assets_dir, generate, region_terrain_dir, write_terrain};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("terrain_bake: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let started = Instant::now();
    let report = match args.first().map(String::as_str) {
        Some("generate-test") if args.len() == 1 => {
            let dir = region_terrain_dir(&assets_dir(), "TestRegion").map_err(|error| error.to_string())?;
            let grid = generate::test_region().map_err(|error| error.to_string())?;
            write_terrain(&dir, &grid).map_err(|error| error.to_string())?
        }
        Some("generate-verdant") if args.len() == 1 => generate_verdant()?,
        Some("bake") => {
            let region = args.get(1).ok_or("bake needs a region name, e.g. `bake VerdantValley`")?;
            let mut requests = Vec::new();
            for flag in &args[2..] {
                match flag.as_str() {
                    "--paths" => requests.push(ModifierRequest::Paths),
                    "--water" => requests.push(ModifierRequest::Water),
                    other => return Err(format!("unknown flag {other:?} (expected --paths or --water)")),
                }
            }
            let paths = BakePaths::new(&assets_dir(), region).map_err(|error| error.to_string())?;
            bake(&paths, &requests).map_err(|error| error.to_string())?
        }
        _ => {
            return Err(
                "usage: terrain_bake generate-test | generate-verdant | bake <Region> [--paths] [--water]".to_owned()
            );
        }
    };
    print_report(&report, started.elapsed().as_secs_f32());
    Ok(())
}

/// `generate-verdant`: recipe + manifest -> `terrain/source/` (16-bit PNG, layout, report) -> bake.
fn generate_verdant() -> Result<BakeReport, String> {
    use terrain_bake::procedural::{generate, manifest, recipe::Recipe, write_source};
    let paths = BakePaths::new(&assets_dir(), "VerdantValley").map_err(|error| error.to_string())?;
    let read = |path: std::path::PathBuf| {
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))
    };
    let recipe =
        Recipe::from_ron(&read(paths.source_dir.join("procedural.ron"))?).map_err(|error| error.to_string())?;
    let targets = manifest::targets(&read(paths.region_dir.join("region.ron"))?).map_err(|error| error.to_string())?;
    let generated = generate(&recipe, &targets).map_err(|error| error.to_string())?;
    let report = &generated.report;
    println!(
        "generated in {:.1} s: heights {:.1}..{:.1} m, {:.1} % steeper than 45 deg, walkable {:.2} km2, hash {}",
        report.seconds,
        report.height_min_m,
        report.height_max_m,
        report.slope_over_45_pct,
        report.walkable_km2,
        report.fnv1a64
    );
    for pad in &report.pads {
        println!("  pad {:<14} max slope {:5.2} deg, max error {:.3} m", pad.name, pad.max_slope_deg, pad.max_error_m);
    }
    for road in &report.roads {
        println!(
            "  road {:<14} {:.0} m, max grade {:.1} %, length deficit {:.0} m",
            road.name,
            road.length_m,
            road.max_grade * 100.0,
            road.deficit_m
        );
    }
    for target in &report.targets {
        println!(
            "  {:<18} manifest y {:6.1}, terrain {:6.1}{}",
            target.id,
            target.manifest_y,
            target.terrain_y,
            if target.reachable { "" } else { "  NOT REACHABLE" }
        );
    }
    println!(
        "  river rises {}, lake shore leaks {}, erosion {:?}",
        report.river_rises, report.lake_leaks, report.erosion
    );
    for file in write_source(&paths.source_dir, &generated).map_err(|error| error.to_string())? {
        println!("  wrote {}", file.display());
    }
    let failures = report.failures();
    if !failures.is_empty() {
        return Err(format!("hard limits broken (source written for inspection): {}", failures.join("; ")));
    }
    let mut report = bake(&paths, &[]).map_err(|error| error.to_string())?;
    report.files.extend(
        terrain_bake::procedural::write_splat(&paths.terrain_dir, &generated).map_err(|error| error.to_string())?,
    );
    report
        .files
        .push(terrain_bake::procedural::write_water(&paths.region_dir, &generated).map_err(|error| error.to_string())?);
    Ok(report)
}

fn print_report(report: &BakeReport, secs: f32) {
    println!(
        "baked {0} x {0} samples, heights {1:.2}..{2:.2} m, {3} chunks in {secs:.1} s",
        report.samples, report.height_range_m.0, report.height_range_m.1, report.chunks
    );
    for file in &report.files {
        println!("  wrote {}", file.display());
    }
}
