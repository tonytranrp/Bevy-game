//! Player volumes: [`AudioSettings`] (one fader 0..=1 per bus) and the `audio` settings section (contract C5).
//! Faders are perceptual (`mixer.rs` maps them to gain: 1 = unity, 0 = silent). The mixer follows the resource.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::sdk::settings::registry::{FieldError, SettingsSection};
use crate::settings_fields;

/// A mixer bus. Every bus feeds `Master`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioBus {
    Master,
    Music,
    Ambience,
    Sfx,
    Ui,
    Vo,
}

/// Player volume faders, 0..=1 each. Persisted as the `audio` settings section.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AudioSettings {
    pub master: f32,
    pub music: f32,
    pub ambience: f32,
    pub sfx: f32,
    pub ui: f32,
    pub vo: f32,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self { master: 1.0, music: 1.0, ambience: 1.0, sfx: 1.0, ui: 1.0, vo: 1.0 }
    }
}

impl AudioSettings {
    /// The fader of `bus`.
    pub fn fader(&self, bus: AudioBus) -> f32 {
        match bus {
            AudioBus::Master => self.master,
            AudioBus::Music => self.music,
            AudioBus::Ambience => self.ambience,
            AudioBus::Sfx => self.sfx,
            AudioBus::Ui => self.ui,
            AudioBus::Vo => self.vo,
        }
    }

    /// The first fader that is not a number in 0..=1, by field name.
    pub fn first_bad(&self) -> Option<&'static str> {
        let fields = [
            ("master", self.master),
            ("music", self.music),
            ("ambience", self.ambience),
            ("sfx", self.sfx),
            ("ui", self.ui),
            ("vo", self.vo),
        ];
        fields.into_iter().find(|(_, value)| !(value.is_finite() && (0.0..=1.0).contains(value))).map(|(name, _)| name)
    }
}

/// The `audio` section. Stored form = [`AudioSettings`] (flat, field names are file identities).
pub struct AudioSection;

impl SettingsSection for AudioSection {
    const KEY: &'static str = "audio";
    const VERSION: u32 = 1;
    type Data = AudioSettings;

    fn capture(world: &World) -> Option<Self::Data> {
        world.get_resource::<AudioSettings>().copied()
    }

    fn validate(data: Self::Data, _world: &World) -> Result<Self::Data, String> {
        match data.first_bad() {
            Some(name) => Err(format!("{name} volume must be 0..=1")),
            None => Ok(data),
        }
    }

    fn apply(world: &mut World, data: Self::Data) {
        if let Some(mut settings) = world.get_resource_mut::<AudioSettings>() {
            settings.set_if_neq(data);
        }
    }

    fn set_field(data: &mut Self::Data, field: &str, value: &str) -> Result<(), FieldError> {
        settings_fields!(data, field, value, [master, music, ambience, sfx, ui, vo])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faders_validate_and_fields_set_by_name() {
        let world = World::new();
        let mut data = AudioSettings::default();
        assert_eq!(AudioSection::validate(data, &world), Ok(data));
        AudioSection::set_field(&mut data, "music", "0.4").expect("music is a field");
        assert!((data.fader(AudioBus::Music) - 0.4).abs() < 1e-6);
        assert_eq!(AudioSection::set_field(&mut data, "bass", "1.0"), Err(FieldError::UnknownField));
        data.vo = 1.5;
        assert_eq!(AudioSection::validate(data, &world), Err("vo volume must be 0..=1".to_owned()));
        data.vo = f32::NAN;
        assert!(AudioSection::validate(data, &world).is_err());
    }

    #[test]
    fn apply_writes_the_live_resource() {
        let mut world = World::new();
        world.init_resource::<AudioSettings>();
        let quiet = AudioSettings { master: 0.5, ..default() };
        AudioSection::apply(&mut world, quiet);
        assert_eq!(*world.resource::<AudioSettings>(), quiet);
        assert_eq!(AudioSection::capture(&world), Some(quiet));
    }
}
