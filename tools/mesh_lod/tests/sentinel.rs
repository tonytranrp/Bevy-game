//! Checks the committed Sentinel LOD file against its source (`assets/Rig/export/Sentinel_Rig.glb`): it must
//! be built from the current source (size + FNV-1a recorded by the tool), hold every level of the spec with
//! falling triangle counts, and bind to the source's skin joints by name. Skips when either file is only a Git
//! LFS pointer (CI checks out without LFS).
//!
//! When this fails after a re-export of the rig: `cargo run -p mesh_lod --release -- sentinel`.

use std::io::Read;
use std::path::{Path, PathBuf};

use mesh_lod::spec::LodSpec;

fn workspace() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// True when the real binary is there (not missing, not an LFS pointer).
fn real_file(path: &Path) -> bool {
    let Ok(mut file) = std::fs::File::open(path) else {
        eprintln!("skipped: {} is missing", path.display());
        return false;
    };
    let mut head = [0u8; 16];
    let read = file.read(&mut head).unwrap_or(0);
    let pointer = head[..read].starts_with(b"version https://");
    if pointer {
        eprintln!("skipped: {} is a Git LFS pointer", path.display());
    }
    !pointer
}

#[test]
fn committed_sentinel_lod_matches_its_source_and_spec() {
    let spec_text = std::fs::read_to_string(workspace().join("assets/Rig/export/lod/lod_spec.ron")).unwrap();
    let spec = LodSpec::from_ron(&spec_text).unwrap();
    let source_path = workspace().join(&spec.source);
    let output_path = workspace().join(&spec.output);
    if !real_file(&source_path) || !real_file(&output_path) {
        return;
    }
    let source = std::fs::read(&source_path).unwrap();
    let output = std::fs::read(&output_path).unwrap();
    let glb = mesh_lod::glb::parse(&output).unwrap();
    let recorded = &glb.json["asset"]["extras"]["mesh_lod"];
    assert_eq!(
        recorded["source_bytes"].as_u64(),
        Some(source.len() as u64),
        "the LOD file is stale: run `cargo run -p mesh_lod --release -- sentinel`"
    );
    assert_eq!(
        recorded["source_fnv1a64"].as_str(),
        Some(format!("{:016x}", mesh_lod::fnv1a64(&source)).as_str()),
        "the LOD file is stale: run `cargo run -p mesh_lod --release -- sentinel`"
    );

    let lod = gltf::Gltf::from_slice(&output).expect("valid glTF");
    let mut names: Vec<String> = spec.levels.iter().map(|level| level.name.clone()).collect();
    names.extend(spec.shadow.iter().map(|shadow| shadow.name.clone()));
    let meshes: Vec<String> = lod.meshes().filter_map(|mesh| mesh.name().map(str::to_owned)).collect();
    assert_eq!(meshes, names);
    let triangles: Vec<u64> =
        lod.meshes().map(|mesh| mesh.extras().as_ref().map_or(0, |raw| triangles_of(raw.get()))).collect();
    let levels = &triangles[..spec.levels.len()];
    assert!(levels.windows(2).all(|pair| pair[1] < pair[0]), "levels get lighter: {triangles:?}");
    if spec.shadow.is_some() {
        assert!(triangles.last() < triangles.first(), "the shadow proxy is lighter than LOD0: {triangles:?}");
    }

    // Same joints, by name, as the source skin (the game binds by name).
    let base = gltf::Gltf::from_slice(&source).unwrap();
    let joint_names = |gltf: &gltf::Gltf| -> Vec<String> {
        gltf.skins()
            .next()
            .map_or_else(Vec::new, |skin| skin.joints().filter_map(|j| j.name().map(str::to_owned)).collect())
    };
    assert_eq!(joint_names(&lod), joint_names(&base));
    for node in lod.nodes().filter(|node| node.mesh().is_some()) {
        assert_eq!(node.skin().map(|skin| skin.index()), Some(0), "{:?} is skinned", node.name());
    }
}

fn triangles_of(raw: &str) -> u64 {
    serde_json::from_str::<serde_json::Value>(raw).ok().and_then(|v| v["lod"]["triangles"].as_u64()).unwrap_or(0)
}
