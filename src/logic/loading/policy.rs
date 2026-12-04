//! Pure loading rules: dependency checks, weighted progress, the failure policy and
//! text clean-up for the default font. No ECS access, so everything here is unit-tested
//! without an `App`.

use std::collections::HashSet;

use crate::sdk::assets::plan::FailurePolicy;
use crate::utils::math::cast::u32_to_f32;

/// Result of a failure under a stage's policy.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FailureOutcome {
    /// Try the failed assets again at `resume_at_secs` (real time).
    Retry { resume_at_secs: f32 },
    /// Out of automatic retries: the player decides (Retry / Skip / Quit).
    Block,
}

/// True when every `after` id that is spawned on this screen is resolved.
/// Ids that are not spawned (disabled stages) count as resolved.
pub fn deps_resolved(after: &[String], resolved: &HashSet<String>, spawned: &HashSet<String>) -> bool {
    after.iter().all(|id| !spawned.contains(id) || resolved.contains(id))
}

/// `loaded / total`, clamped to 0..=1; 1.0 when `total` is 0 (nothing to wait for).
pub fn stage_fraction(loaded: u32, total: u32) -> f32 {
    if total == 0 {
        1.0
    } else {
        (u32_to_f32(loaded) / u32_to_f32(total)).clamp(0.0, 1.0)
    }
}

/// Weighted mean of `(weight, fraction)` pairs, clamped to 0..=1.
/// 0.0 when the weights add up to 0 (nothing to show).
pub fn weighted_overall(parts: impl IntoIterator<Item = (f32, f32)>) -> f32 {
    let (sum, weight) = parts
        .into_iter()
        .fold((0.0_f32, 0.0_f32), |(sum, total), (w, f)| (sum + w * f, total + w));
    if weight > 0.0 {
        (sum / weight).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// What to do after a failure, given the automatic attempts already used.
pub fn on_failure(attempts: u32, policy: &FailurePolicy, now_secs: f32) -> FailureOutcome {
    if attempts < policy.auto_retries {
        FailureOutcome::Retry {
            resume_at_secs: now_secs + policy.retry_delay_secs,
        }
    } else {
        FailureOutcome::Block
    }
}

/// True when nothing finished or failed for the stage's stall timeout.
/// `running_since_secs` is when the stage last (re)started, so time spent waiting
/// for a retry or for the player never counts as a stall.
pub fn is_stalled(last_change_secs: f32, running_since_secs: f32, now_secs: f32, policy: &FailurePolicy) -> bool {
    now_secs - last_change_secs.max(running_since_secs) >= policy.stall_timeout_secs
}

/// Text for the default UI font: printable ASCII only, every other character becomes `?`.
pub fn ascii_only(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_ascii_graphic() || c == ' ' { c } else { '?' })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::testing::assert_exact_eq;

    fn policy(auto_retries: u32) -> FailurePolicy {
        FailurePolicy {
            auto_retries,
            retry_delay_secs: 0.5,
            stall_timeout_secs: 10.0,
            skippable: true,
        }
    }

    fn ids(list: &[&str]) -> HashSet<String> {
        list.iter().map(|id| (*id).to_owned()).collect()
    }

    #[test]
    fn weighted_overall_matches_hand_math() {
        // Boot weights 1/1/12/2/1: fonts and manifests done, parts half, cloth a quarter, valley 0.
        let parts = [(1.0, 1.0), (1.0, 1.0), (12.0, 0.5), (2.0, 0.25), (1.0, 0.0)];
        let expected = (1.0 + 1.0 + 6.0 + 0.5 + 0.0) / 17.0;
        assert!((weighted_overall(parts) - expected).abs() < 1e-6);
        assert_exact_eq!(weighted_overall([(0.0, 1.0), (0.0, 0.5)]), 0.0);
        assert_exact_eq!(weighted_overall(std::iter::empty()), 0.0);
        assert_exact_eq!(weighted_overall([(1.0, 2.0)]), 1.0, "clamped");
        assert_exact_eq!(stage_fraction(3, 4), 0.75);
        assert_exact_eq!(stage_fraction(0, 0), 1.0);
    }

    #[test]
    fn deps_resolved_treats_disabled_as_done() {
        let spawned = ids(&["fonts", "manifests", "armour_parts"]);
        // "pipelines" is disabled (not spawned): it counts as resolved.
        let after = vec!["armour_parts".to_owned(), "pipelines".to_owned()];
        assert!(!deps_resolved(&after, &ids(&[]), &spawned));
        assert!(deps_resolved(&after, &ids(&["armour_parts"]), &spawned));
        assert!(deps_resolved(&["pipelines".to_owned()], &ids(&[]), &spawned));
        assert!(deps_resolved(&[], &ids(&[]), &spawned));
    }

    #[test]
    fn failure_policy_retries_then_blocks() {
        let two = policy(2);
        assert_eq!(on_failure(0, &two, 3.0), FailureOutcome::Retry { resume_at_secs: 3.5 });
        assert_eq!(on_failure(1, &two, 4.0), FailureOutcome::Retry { resume_at_secs: 4.5 });
        assert_eq!(on_failure(2, &two, 5.0), FailureOutcome::Block);
        assert_eq!(on_failure(0, &policy(0), 5.0), FailureOutcome::Block);

        // Stall: counted from the later of the last change and the (re)start.
        let p = policy(1);
        assert!(!is_stalled(0.0, 0.0, 9.9, &p));
        assert!(is_stalled(0.0, 0.0, 10.0, &p));
        assert!(!is_stalled(5.0, 0.0, 14.0, &p), "a recent change resets the timer");
        assert!(!is_stalled(0.0, 20.0, 25.0, &p), "a manual retry resets the timer");
        assert!(is_stalled(0.0, 20.0, 30.0, &p));
    }

    #[test]
    fn ascii_only_replaces_non_ascii() {
        assert_eq!(ascii_only("Left_03_Elbow.gltf: not found"), "Left_03_Elbow.gltf: not found");
        assert_eq!(ascii_only("a\u{b7}b \u{2713}"), "a?b ?");
        assert_eq!(ascii_only("tab\there\nline"), "tab?here?line");
        assert!(ascii_only("caf\u{e9} \u{1F600}").chars().all(|c| c.is_ascii_graphic() || c == ' '));
    }
}
