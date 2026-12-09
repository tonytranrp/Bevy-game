//! What a build produced (printed by the CLI, pasted into the run LOG).

use std::fmt;

/// One output level.
#[derive(Debug, Clone, PartialEq)]
pub struct LevelReport {
    pub name: String,
    pub triangles: usize,
    pub vertices: usize,
    pub primitives: usize,
    pub materials: usize,
    /// Largest simplification error over the level's primitives (metres, bind space).
    pub error_m: f32,
}

/// The whole build.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Report {
    pub source_triangles: usize,
    pub source_vertices: usize,
    pub source_primitives: usize,
    pub source_materials: usize,
    pub source_textures: usize,
    pub output_materials: usize,
    pub output_textures: usize,
    pub output_images: usize,
    pub levels: Vec<LevelReport>,
    pub file_bytes: usize,
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "source: {} triangles, {} vertices, {} primitives, {} materials, {} textures",
            self.source_triangles,
            self.source_vertices,
            self.source_primitives,
            self.source_materials,
            self.source_textures
        )?;
        writeln!(
            f,
            "output: {} materials, {} textures, {} images, {:.1} MB",
            self.output_materials,
            self.output_textures,
            self.output_images,
            self.file_bytes as f64 / 1_048_576.0
        )?;
        writeln!(f, "| level | triangles | % of source | vertices | primitives | materials | error (mm) |")?;
        writeln!(f, "|---|---|---|---|---|---|---|")?;
        for level in &self.levels {
            let percent = if self.source_triangles == 0 {
                0.0
            } else {
                level.triangles as f64 * 100.0 / self.source_triangles as f64
            };
            writeln!(
                f,
                "| {} | {} | {percent:.1} | {} | {} | {} | {:.3} |",
                level.name,
                level.triangles,
                level.vertices,
                level.primitives,
                level.materials,
                level.error_m * 1000.0
            )?;
        }
        Ok(())
    }
}
