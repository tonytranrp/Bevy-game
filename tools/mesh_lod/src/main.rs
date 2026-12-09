//! Offline mesh tool for the triangle-trimming stage: NOT IMPLEMENTED.
//!
//! Planned: seam-locked simplification and LOD chains (meshopt + gltf, added to this crate's
//! `Cargo.toml` when the tool is built; see `Design/Environment Design/07_asset_pipeline.md`).
//! Today it only reports that it is a stub and exits with status 2, so no script mistakes it
//! for a successful run.

use std::process::ExitCode;

/// Exit status of the stub: "not implemented".
const NOT_IMPLEMENTED: u8 = 2;

fn main() -> ExitCode {
    eprintln!("mesh_lod: not implemented yet (planned: seam-locked simplification and LOD chains with meshopt)");
    ExitCode::from(NOT_IMPLEMENTED)
}
