//! Stable string ids of world content. They are save-file identities: never rename one that shipped.
//!
//! Format rule (checked when an id is created or deserialized, so an id value is always well-formed):
//! - 1 to [`MAX_ID_LEN`] characters;
//! - only lowercase ASCII letters `a-z`, digits `0-9`, `_` and `-`;
//! - starts with a letter.
//!
//! Examples: `verdant_valley`, `dam-crest`, `quartz_outcrop_02`. Display names are separate fields
//! (they may change and be translated); ids never change.

use std::fmt;

use serde::{Deserialize, Serialize};

/// Longest allowed id.
pub const MAX_ID_LEN: usize = 64;

/// Why a text is not a valid id.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("invalid {kind} id {text:?}: use 1-64 of a-z 0-9 _ -, starting with a letter")]
pub struct IdError {
    /// Which id type rejected it, e.g. "region".
    pub kind: &'static str,
    /// The rejected text.
    pub text: String,
}

/// Checks the format rule (see the module doc).
pub fn is_valid_id(text: &str) -> bool {
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    text.len() <= MAX_ID_LEN
        && first.is_ascii_lowercase()
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

/// Defines one id newtype: validated `new`, serde through `String`, `Display`, `as_str`.
macro_rules! define_id {
    ($(#[$doc:meta])* $name:ident, $kind:literal) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(String);

        impl $name {
            /// Which kind of id this is (used in error texts).
            pub const KIND: &'static str = $kind;

            /// A validated id.
            pub fn new(text: impl Into<String>) -> Result<Self, IdError> {
                let text = text.into();
                if is_valid_id(&text) {
                    Ok(Self(text))
                } else {
                    Err(IdError { kind: $kind, text })
                }
            }

            /// The id text.
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl TryFrom<String> for $name {
            type Error = IdError;

            fn try_from(text: String) -> Result<Self, Self::Error> {
                Self::new(text)
            }
        }

        impl From<$name> for String {
            fn from(id: $name) -> Self {
                id.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

define_id!(
    /// A region, e.g. `verdant_valley` (one entry of `assets/config/regions.ron`).
    RegionId,
    "region"
);
define_id!(
    /// A zone inside a region, e.g. `home_base_terrace`.
    ZoneId,
    "zone"
);
define_id!(
    /// A teleport point (pad) inside a region, e.g. `valley_mouth`. Unique within its region.
    TeleportPointId,
    "teleport point"
);
define_id!(
    /// An energy site, e.g. `verdant_dam`. Unique in the whole world (unlock requirements name it).
    SiteId,
    "site"
);
define_id!(
    /// An inventory item, e.g. `quartz` (`assets/config/recipes.ron`).
    ItemId,
    "item"
);
define_id!(
    /// A refining recipe, e.g. `electrolysis`.
    RecipeId,
    "recipe"
);
define_id!(
    /// A kind of resource node, e.g. `quartz_outcrop` (what it yields and how fast it respawns).
    NodeKindId,
    "node kind"
);
define_id!(
    /// One placed resource node, e.g. `meadow_quartz_01`. Unique within its region.
    NodeId,
    "node"
);
define_id!(
    /// A kind of refining station, e.g. `electrolyser`.
    StationKindId,
    "station kind"
);
define_id!(
    /// One placed refining station, e.g. `base_electrolyser`. Unique within its region.
    StationId,
    "station"
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_rule() {
        for good in ["a", "verdant_valley", "dam-crest", "quartz_outcrop_02", &"a".repeat(MAX_ID_LEN)] {
            assert!(is_valid_id(good), "{good:?} should be valid");
        }
        for bad in ["", "Verdant", "1st", "_x", "-x", "with space", "caf\u{e9}", "a.b", &"a".repeat(MAX_ID_LEN + 1)] {
            assert!(!is_valid_id(bad), "{bad:?} should be invalid");
        }
    }

    #[test]
    fn serde_rejects_malformed_ids() {
        let ok: RegionId = ron::from_str("\"verdant_valley\"").expect("valid id");
        assert_eq!(ok.as_str(), "verdant_valley");
        assert_eq!(ron::to_string(&ok).expect("serialize"), "\"verdant_valley\"");
        let error = ron::from_str::<RegionId>("\"Verdant Valley\"").expect_err("malformed id");
        assert!(error.to_string().contains("invalid region id"), "{error}");
        assert_eq!(
            SiteId::new("Dam"),
            Err(IdError { kind: "site", text: "Dam".to_owned() })
        );
    }
}
