//! Self fade (STUB, Phase 2): below `self_fade.start_m` from the pivot the Sentinel's parts dither-fade,
//! invisible at `end_m`, so the inside of the armour never shows. Pure maths, tested; the dithered
//! armour material comes in Phase 2.

/// Pure: the Sentinel's opacity for a lens `distance_m` from the pivot (1 = opaque).
pub fn self_fade_alpha(distance_m: f32, start_m: f32, end_m: f32) -> f32 {
    if !distance_m.is_finite() {
        return 1.0;
    }
    if start_m <= end_m {
        return if distance_m > end_m { 1.0 } else { 0.0 };
    }
    ((distance_m - end_m) / (start_m - end_m)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fades_between_start_and_end() {
        assert!((self_fade_alpha(1.0, 0.6, 0.35) - 1.0).abs() < 1e-6);
        assert!(self_fade_alpha(0.3, 0.6, 0.35).abs() < 1e-6);
        assert!((self_fade_alpha(0.475, 0.6, 0.35) - 0.5).abs() < 1e-5);
        assert!((self_fade_alpha(f32::NAN, 0.6, 0.35) - 1.0).abs() < 1e-6);
        assert!(self_fade_alpha(0.3, 0.3, 0.3).abs() < 1e-6, "degenerate range = hard cut");
    }
}
