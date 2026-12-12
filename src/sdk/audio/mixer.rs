//! The mixer graph (only with an active output, see `backend.rs`), built on seedling's `Empty` template:
//!
//! ```text
//! MusicDeckPool -> Music ─┐
//!                Ambience ─┤
//! Default/DynamicBus -> Sfx ─┼─> Master (MainBus) -> PeakMeter -> Limiter (ceiling from audio.ron) -> output
//!         UiPool -> Ui ───┤
//!                      Vo ─┘
//! ```
//!
//! Each bus is a `VolumeNode` tagged [`MixerBus`]; its gain follows the player's fader in [`AudioSettings`]
//! (perceptual mapping). Seedling types stay in `sdk/audio`.

use bevy::prelude::*;
use bevy_seedling::firewheel::nodes::peak_meter::{PeakMeterNode, PeakMeterState};
#[cfg(feature = "dev")]
use bevy_seedling::node::AudioState;
use bevy_seedling::pool::dynamic::DynamicBus;
use bevy_seedling::prelude::*;

use super::settings::{AudioBus, AudioSettings};
use super::tuning::AudioTuning;

/// Music bus label (connection target).
#[derive(NodeLabel, Debug, Clone, PartialEq, Eq, Hash)]
pub struct MusicBus;
/// Ambience bus label.
#[derive(NodeLabel, Debug, Clone, PartialEq, Eq, Hash)]
pub struct AmbienceBus;
/// Sound-effects bus label.
#[derive(NodeLabel, Debug, Clone, PartialEq, Eq, Hash)]
pub struct SfxBus;
/// Interface bus label.
#[derive(NodeLabel, Debug, Clone, PartialEq, Eq, Hash)]
pub struct UiBus;
/// Voice bus label.
#[derive(NodeLabel, Debug, Clone, PartialEq, Eq, Hash)]
pub struct VoBus;

/// The music deck's pool (one player at a time today; two samplers for a later crossfade).
#[derive(PoolLabel, Debug, Clone, PartialEq, Eq, Hash)]
pub struct MusicDeckPool;

/// One-shot interface cues (front-end keyframes).
#[derive(PoolLabel, Debug, Clone, PartialEq, Eq, Hash)]
pub struct UiPool;

/// Marks a bus `VolumeNode`.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct MixerBus(pub AudioBus);

/// Marks the master peak meter.
#[derive(Component, Debug, Clone, Copy)]
pub struct MasterMeter;

/// Builds the graph and keeps the bus gains on the faders. Only added with an active output.
pub(super) fn plugin(app: &mut App) {
    app.insert_resource(AudioGraphTemplate::Empty)
        // Seedling registers the meter's state only with its "effects" feature (off): the node too.
        .register_simple_node::<PeakMeterNode<2>>()
        .register_node_state::<PeakMeterNode<2>, PeakMeterState<2>>()
        .add_systems(Startup, build_graph)
        .add_systems(PostUpdate, apply_bus_faders);
}

/// The gain of a fader position 0..=1 (perceptual: 1 = unity, 0 = silent).
pub fn fader_gain(fader: f32) -> Volume {
    let fader = if fader.is_finite() { fader.clamp(0.0, 1.0) } else { 0.0 };
    PerceptualVolume::new().perceptual_to_volume(fader)
}

fn build_graph(mut commands: Commands, tuning: Res<AudioTuning>) {
    let limiter = tuning.limiter;
    commands
        .spawn((MainBus, MixerBus(AudioBus::Master), VolumeNode::default(), Name::new("Master bus")))
        .chain_node((PeakMeterNode::<2> { enabled: true }, MasterMeter, Name::new("Master peak meter")))
        .chain_node((
            LimiterNode::new(limiter.attack_secs, limiter.release_secs),
            LimiterConfig { headroom: Volume::Decibels(-limiter.ceiling_db), ..default() },
            Name::new("Master limiter"),
        ))
        .connect(AudioGraphOutput);

    commands
        .spawn((MusicBus, MixerBus(AudioBus::Music), VolumeNode::default(), Name::new("Music bus")))
        .connect(MainBus);
    commands
        .spawn((AmbienceBus, MixerBus(AudioBus::Ambience), VolumeNode::default(), Name::new("Ambience bus")))
        .connect(MainBus);
    commands.spawn((SfxBus, MixerBus(AudioBus::Sfx), VolumeNode::default(), Name::new("Sfx bus"))).connect(MainBus);
    commands.spawn((UiBus, MixerBus(AudioBus::Ui), VolumeNode::default(), Name::new("Ui bus"))).connect(MainBus);
    commands.spawn((VoBus, MixerBus(AudioBus::Vo), VolumeNode::default(), Name::new("Vo bus"))).connect(MainBus);

    // Seedling's default targets: players without a pool label, players with their own effects.
    commands
        .spawn((SamplerPool(DefaultPool), sample_effects![VolumeNode::default()], Name::new("Default pool")))
        .connect(SfxBus);
    commands.spawn((DynamicBus, VolumeNode::default(), Name::new("Dynamic bus"))).connect(SfxBus);
    commands.spawn((SamplerPool(UiPool), PoolSize(2..=8), Name::new("Ui pool"))).connect(UiBus);
    // The deck's gain is the pool's own volume node; silent until a cue fades in.
    commands
        .spawn((
            SamplerPool(MusicDeckPool),
            PoolSize(2..=2),
            VolumeNode { volume: Volume::SILENT, ..default() },
            Name::new("Music deck pool"),
        ))
        .connect(MusicBus);
}

/// Bus gains follow the faders (every frame the settings changed, and once at the start).
fn apply_bus_faders(settings: Res<AudioSettings>, mut buses: Query<(Ref<MixerBus>, &mut VolumeNode)>) {
    for (bus, mut node) in &mut buses {
        if !(settings.is_changed() || bus.is_added()) {
            continue;
        }
        let volume = fader_gain(settings.fader(bus.0));
        if node.volume != volume {
            node.volume = volume;
        }
    }
}

#[cfg(feature = "dev")]
/// The master peak in `dBFS` (`None` before the meter is in the graph; `-inf` = silence).
pub fn master_peak_db(meters: &Query<&AudioState<PeakMeterState<2>>, With<MasterMeter>>) -> Option<f32> {
    let state = meters.iter().next()?;
    let [left, right] = state.0.peak_gain_db(-100.0);
    Some(left.max(right))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faders_map_to_unity_and_silence() {
        assert!((fader_gain(1.0).amp() - 1.0).abs() < 1e-6);
        assert!(fader_gain(0.0).amp().abs() < 1e-9);
        assert!(fader_gain(f32::NAN).amp().abs() < 1e-9);
        // Perceptual: half the fader is far below half the amplitude (about -25 dB).
        assert!(fader_gain(0.5).amp() < 0.1);
        assert!(fader_gain(0.9).amp() > fader_gain(0.5).amp());
    }
}
