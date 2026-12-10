//! LOD + shadow-proxy generator CLI (see the crate doc in `lib.rs`).
//!
//! ```text
//! cargo run -p mesh_lod --release -- sentinel
//!     # assets/Rig/export/Sentinel_Rig.glb -> assets/Rig/export/lod/Sentinel_Lod.glb (spec: lod/lod_spec.ron)
//! cargo run -p mesh_lod --release -- lod <in.glb> <out.glb> [--ratios 0.5,0.2,0.06] [--shadow 0.04]
//!     [--errors 0.0005,0.002,0.008] [--no-merge] [--no-animations]
//! cargo run -p mesh_lod --release -- dedupe <in.glb> <out.glb>
//!     # identical materials / textures stored once (meshes, skins, clips untouched); in == out is fine
//! ```

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use mesh_lod::spec::{LevelSpec, LodSpec, ShadowSpec};
use mesh_lod::{LodError, build, glb};

/// The Sentinel's spec, relative to the workspace root.
const SENTINEL_SPEC: &str = "assets/Rig/export/lod/lod_spec.ron";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("mesh_lod: {message}");
            ExitCode::FAILURE
        }
    }
}

/// The workspace root (this crate lives in `tools/mesh_lod`).
fn workspace() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &Path) -> Result<Vec<u8>, LodError> {
    std::fs::read(path).map_err(|source| LodError::Io { path: path.to_owned(), source })
}

fn parse_list(text: &str, flag: &str) -> Result<Vec<f32>, String> {
    text.split(',')
        .map(|item| item.trim().parse::<f32>().map_err(|_| format!("{flag}: {item:?} is not a number")))
        .collect()
}

fn generic_spec(args: &[String]) -> Result<LodSpec, String> {
    let (Some(input), Some(output)) = (args.first(), args.get(1)) else {
        return Err("lod needs <in.glb> <out.glb>".to_owned());
    };
    let mut ratios = vec![0.5, 0.2, 0.06];
    let mut errors = vec![0.0005, 0.002, 0.008];
    let mut shadow = Some(0.04);
    let mut merge = true;
    let mut animations = true;
    let mut rest = args.iter().skip(2);
    while let Some(flag) = rest.next() {
        match flag.as_str() {
            "--ratios" => ratios = parse_list(rest.next().ok_or("--ratios needs a list")?, flag)?,
            "--errors" => errors = parse_list(rest.next().ok_or("--errors needs a list")?, flag)?,
            "--shadow" => {
                let value = rest.next().ok_or("--shadow needs a ratio (0 = none)")?;
                let ratio: f32 = value.parse().map_err(|_| format!("--shadow: {value:?} is not a number"))?;
                shadow = (ratio > 0.0).then_some(ratio);
            }
            "--no-merge" => merge = false,
            "--no-animations" => animations = false,
            other => return Err(format!("unknown flag {other:?}")),
        }
    }
    if errors.len() != ratios.len() {
        return Err(format!("{} ratios but {} errors", ratios.len(), errors.len()));
    }
    let levels = ratios
        .iter()
        .zip(&errors)
        .enumerate()
        .map(|(index, (ratio, error))| LevelSpec {
            name: format!("LOD{}", index + 1),
            ratio: *ratio,
            max_error_m: *error,
            permissive: false,
            lock_borders: None,
            attribute_scale: 1.0,
            prune: false,
        })
        .collect();
    Ok(LodSpec {
        source: input.clone(),
        output: output.clone(),
        levels,
        shadow: shadow.map(|ratio| ShadowSpec {
            name: "Shadow".to_owned(),
            ratio,
            max_error_m: 0.02,
            keep_normals: false,
            sloppy: false,
        }),
        merge,
        keep_animations: animations,
        lock_borders: true,
        normal_weight: 0.5,
        uv_weight: 0.5,
    })
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("dedupe") {
        let (Some(input), Some(output)) = (args.get(1), args.get(2)) else {
            return Err("dedupe needs <in.glb> <out.glb>".to_owned());
        };
        let bytes = read(Path::new(input)).map_err(|error| error.to_string())?;
        let (out, [materials, textures, new_materials, new_textures]) =
            mesh_lod::dedupe_materials(&bytes).map_err(|error| error.to_string())?;
        let encoded = glb::encode(&out).map_err(|error| error.to_string())?;
        std::fs::write(output, &encoded).map_err(|error| format!("{output}: {error}"))?;
        println!("{materials} materials -> {new_materials}, {textures} textures -> {new_textures}; wrote {output}");
        return Ok(());
    }
    let (spec, input, output) = match args.first().map(String::as_str) {
        Some("sentinel") if args.len() == 1 => {
            let path = workspace().join(SENTINEL_SPEC);
            let text = std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
            let spec = LodSpec::from_ron(&text).map_err(|error| error.to_string())?;
            let (input, output) = (workspace().join(&spec.source), workspace().join(&spec.output));
            (spec, input, output)
        }
        Some("lod") => {
            let spec = generic_spec(&args[1..])?;
            let (input, output) = (PathBuf::from(&spec.source), PathBuf::from(&spec.output));
            (spec, input, output)
        }
        _ => {
            return Err("usage: mesh_lod sentinel | mesh_lod lod <in.glb> <out.glb> [--ratios a,b,c] \
                        [--errors a,b,c] [--shadow r] [--no-merge] [--no-animations]"
                .to_owned());
        }
    };
    let started = Instant::now();
    let bytes = read(&input).map_err(|error| error.to_string())?;
    let (out, mut report) = build(&bytes, &spec).map_err(|error| error.to_string())?;
    let encoded = glb::encode(&out).map_err(|error| error.to_string())?;
    report.file_bytes = encoded.len();
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    std::fs::write(&output, &encoded).map_err(|error| format!("{}: {error}", output.display()))?;
    println!("{report}");
    println!("wrote {} in {:.1} s", output.display(), started.elapsed().as_secs_f32());
    Ok(())
}
