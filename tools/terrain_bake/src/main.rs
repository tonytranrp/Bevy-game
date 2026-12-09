//! Terrain baker CLI (see the crate doc in `lib.rs`).
//!
//! ```text
//! cargo run -p terrain_bake -- generate-test            # assets/Regions/TestRegion/terrain/*
//! cargo run -p terrain_bake -- bake <Region>            # from terrain/source/heightmap_src.png
//! cargo run -p terrain_bake -- bake <Region> --paths --water   # + planned road / river steps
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
            return Err("usage: terrain_bake generate-test | terrain_bake bake <Region> [--paths] [--water]".to_owned());
        }
    };
    print_report(&report, started.elapsed().as_secs_f32());
    Ok(())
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
