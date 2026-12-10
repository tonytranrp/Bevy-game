//! The live settings as a flat list of fields, for a settings screen: `<section>.<field>` keys with their current
//! RON value text, read through the registry's type-erased `capture` (no section is named here). Only flat
//! sections are listed (`(field: value, ...)`); a field holding a list or map (the input bindings) is left out:
//! it has its own rebinding flow.
//!
//! [`cycled_value`] proposes the next value of a field for a "cycle" control: a bool flips, a number steps by
//! [`NUMBER_STEP`] of itself (at least [`NUMBER_MIN_STEP`]) up or down, a choice field (an enum the section lists
//! in `SettingsSection::choices`) moves to the next or previous choice, wrapping. Out-of-range results are left to
//! the section's own validation (the order is refused with a reason, never clamped here).

use bevy::prelude::*;

use super::registry::SettingsRegistry;

/// A number cycles by this share of its value.
pub const NUMBER_STEP: f64 = 0.1;
/// The smallest number step (so 0 can move).
pub const NUMBER_MIN_STEP: f64 = 0.05;

/// What kind of value a field holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    Bool,
    Number,
    /// One of the section's listed choices (`LiveField::choices`).
    Choice,
    /// Anything else: shown, not cycled.
    Other,
}

/// One live settings field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveField {
    /// `<section>.<field>` (the `ChangeSettingRequested` key).
    pub key: String,
    /// The current value as RON text, e.g. `true`, `70.0`, `Left`, `Some(Smaa)`.
    pub value: String,
    pub kind: FieldKind,
    /// The choices of a [`FieldKind::Choice`] field in cycle order (empty otherwise).
    pub choices: &'static [&'static str],
}

impl LiveField {
    /// The section key (`camera` of `camera.fov_deg`).
    pub fn section(&self) -> &str {
        self.key.split_once('.').map_or(self.key.as_str(), |(section, _)| section)
    }

    /// The field name (`fov_deg` of `camera.fov_deg`).
    pub fn name(&self) -> &str {
        self.key.split_once('.').map_or(self.key.as_str(), |(_, name)| name)
    }
}

/// Every field of every flat registered section, in registration then declaration order.
pub fn live_fields(world: &World) -> Vec<LiveField> {
    let Some(registry) = world.get_resource::<SettingsRegistry>() else {
        return Vec::new();
    };
    let mut fields = Vec::new();
    for entry in registry.entries() {
        let Some(text) = (entry.capture)(world) else { continue };
        for (name, value) in split_struct(&text) {
            if value.starts_with(['[', '{']) || value.contains('{') {
                continue;
            }
            let choices = (entry.choices)(&name);
            let kind = if choices.is_empty() { kind_of(&value) } else { FieldKind::Choice };
            fields.push(LiveField { key: format!("{}.{name}", entry.key), value, kind, choices });
        }
    }
    fields
}

/// The value a cycle control sends for `field`: `up` = the next larger number (bools just flip); `None` for
/// fields that do not cycle.
pub fn cycled_value(field: &LiveField, up: bool) -> Option<String> {
    match field.kind {
        FieldKind::Bool => Some(if field.value == "true" { "false" } else { "true" }.to_owned()),
        FieldKind::Number => {
            let value: f64 = field.value.parse().ok()?;
            let step = (value.abs() * NUMBER_STEP).max(NUMBER_MIN_STEP);
            let next = if up { value + step } else { value - step };
            // Two decimals keep the stored text tidy (settings are not that precise).
            let rounded = (next * 100.0).round() / 100.0;
            Some(format!("{rounded:?}"))
        }
        FieldKind::Choice => {
            let count = field.choices.len();
            if count == 0 {
                return None;
            }
            // An unknown current value starts the cycle at the first choice.
            let next = match field.choices.iter().position(|choice| *choice == field.value) {
                Some(index) if up => (index + 1) % count,
                Some(index) => (index + count - 1) % count,
                None => 0,
            };
            field.choices.get(next).map(|choice| (*choice).to_owned())
        }
        FieldKind::Other => None,
    }
}

fn kind_of(value: &str) -> FieldKind {
    if value == "true" || value == "false" {
        FieldKind::Bool
    } else if value.parse::<f64>().is_ok_and(f64::is_finite) {
        FieldKind::Number
    } else {
        FieldKind::Other
    }
}

/// `(a: 1, b: Some(X), c: [..])` -> `[("a", "1"), ("b", "Some(X)"), ("c", "[..]")]` (top-level fields only).
fn split_struct(text: &str) -> Vec<(String, String)> {
    let inner = text.trim().strip_prefix('(').and_then(|rest| rest.strip_suffix(')')).unwrap_or("");
    let mut parts = Vec::new();
    let (mut depth, mut in_string, mut start) = (0i32, false, 0usize);
    for (index, c) in inner.char_indices() {
        match c {
            '"' => in_string = !in_string,
            '(' | '[' | '{' if !in_string => depth += 1,
            ')' | ']' | '}' if !in_string => depth -= 1,
            ',' if !in_string && depth == 0 => {
                parts.push(inner.get(start..index).unwrap_or(""));
                start = index + 1;
            }
            _ => {}
        }
    }
    parts.push(inner.get(start..).unwrap_or(""));
    parts
        .into_iter()
        .filter_map(|part| {
            let (name, value) = part.split_once(':')?;
            let (name, value) = (name.trim(), value.trim());
            (!name.is_empty() && !value.is_empty()).then(|| (name.to_owned(), value.to_owned()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk::settings::sections::AccessibilitySection;
    use crate::sdk::settings::{AccessibilitySettings, RegisterSettingsSection};

    #[test]
    fn flat_sections_are_listed_with_their_kinds() {
        assert_eq!(
            split_struct("(a:true,b:Some(X),c:[1,2],d:\"x,y\",e:-1.5)"),
            [("a", "true"), ("b", "Some(X)"), ("c", "[1,2]"), ("d", "\"x,y\""), ("e", "-1.5")]
                .map(|(a, b)| (a.to_owned(), b.to_owned()))
        );
        let mut app = App::new();
        app.init_resource::<AccessibilitySettings>().register_settings_section::<AccessibilitySection>();
        let fields = live_fields(app.world());
        let keys: Vec<&str> = fields.iter().map(|field| field.key.as_str()).collect();
        assert_eq!(keys, ["accessibility.reduced_motion", "accessibility.reduce_flashing", "accessibility.ui_scale"]);
        assert_eq!(fields[0].kind, FieldKind::Bool);
        assert_eq!(fields[2].kind, FieldKind::Number);
    }

    #[test]
    fn cycling_flips_bools_and_steps_numbers() {
        let field =
            |value: &str, kind| LiveField { key: "s.f".to_owned(), value: value.to_owned(), kind, choices: &[] };
        assert_eq!(cycled_value(&field("true", FieldKind::Bool), true).as_deref(), Some("false"));
        assert_eq!(cycled_value(&field("1.0", FieldKind::Number), true).as_deref(), Some("1.1"));
        assert_eq!(cycled_value(&field("70.0", FieldKind::Number), false).as_deref(), Some("63.0"));
        assert_eq!(cycled_value(&field("0.0", FieldKind::Number), true).as_deref(), Some("0.05"));
        assert_eq!(cycled_value(&field("Left", FieldKind::Other), true), None);
        let choice = |value: &str| LiveField {
            key: "camera.shoulder".to_owned(),
            value: value.to_owned(),
            kind: FieldKind::Choice,
            choices: &["Left", "Centre", "Right"],
        };
        assert_eq!(cycled_value(&choice("Left"), true).as_deref(), Some("Centre"));
        assert_eq!(cycled_value(&choice("Right"), true).as_deref(), Some("Left"), "wraps");
        assert_eq!(cycled_value(&choice("Left"), false).as_deref(), Some("Right"), "wraps back");
        assert_eq!(cycled_value(&choice("Odd"), true).as_deref(), Some("Left"));
        assert_eq!((choice("x").section(), choice("x").name()), ("camera", "shoulder"));
    }

    #[test]
    fn choice_fields_are_found_through_the_registry() {
        use crate::sdk::settings::sections::GraphicsSection;
        let mut app = App::new();
        let mut settings =
            crate::sdk::settings::CameraSettings::from_tuning(&crate::sdk::camera::config::CameraTuning::fallback());
        settings.graphics.profile = crate::sdk::camera::render::RenderProfileKind::High;
        app.insert_resource(settings).register_settings_section::<GraphicsSection>();
        let fields = live_fields(app.world());
        let profile = fields.iter().find(|field| field.key == "graphics.profile").expect("listed");
        assert_eq!((profile.kind, profile.value.as_str()), (FieldKind::Choice, "High"));
        assert_eq!(cycled_value(profile, true).as_deref(), Some("Ultra"));
        let aa = fields.iter().find(|field| field.key == "graphics.aa_override").expect("listed");
        assert_eq!((aa.kind, aa.value.as_str()), (FieldKind::Choice, "None"));
    }
}
