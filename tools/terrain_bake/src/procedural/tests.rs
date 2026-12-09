//! Whole-generator checks on the small test recipe (257 x 257 m, a few seconds).

use super::recipe::tests::small_recipe;
use super::*;

#[test]
fn small_region_is_deterministic_and_meets_the_hard_limits() {
    let recipe = small_recipe();
    let a = generate(&recipe, &[]).expect("generate");
    let b = generate(&recipe, &[]).expect("generate");
    assert_eq!(a.report.fnv1a64, b.report.fnv1a64, "same recipe, same bytes");
    assert!(a.report.failures().is_empty(), "{:?}", a.report.failures());
    assert_eq!(a.report.clamped_cells, 0);
    let pad = &a.report.pads[0];
    assert!(pad.max_slope_deg <= 3.0 && pad.max_error_m <= 0.05, "{pad:?}");

    let mut other = recipe.clone();
    other.seed += 1;
    let c = generate(&other, &[]).expect("generate");
    assert_ne!(a.report.fnv1a64, c.report.fnv1a64, "another seed, another terrain");
}

#[test]
fn landforms_land_where_the_recipe_puts_them() {
    let recipe = small_recipe();
    let generated = generate(&recipe, &[]).expect("generate");
    let shape = field::Shape { samples: 257, size_m: 256.0 };
    let h = |x: f32, z: f32| field::sample(shape, &generated.grid.heights, [x, z]);
    // Dam crest flat at its height; lake bed below the FSL; the ring outside the shore above it.
    assert!((h(0.0, -10.0) - recipe.dam.crest_m).abs() < 0.1, "crest {}", h(0.0, -10.0));
    assert!(h(0.0, -35.0) < recipe.lake.fsl_m - 2.0, "lake bed {}", h(0.0, -35.0));
    // River channel lower than its banks; bed around the control heights.
    let bed = h(0.0, 60.0);
    assert!((bed - 47.0).abs() < 1.5, "bed {bed}");
    assert!(h(25.0, 60.0) > bed + 1.0, "floodplain / walls above the channel");
    // Walls rise away from the valley axis.
    assert!(h(-100.0, 40.0) > h(-20.0, 40.0) + 10.0);
}
