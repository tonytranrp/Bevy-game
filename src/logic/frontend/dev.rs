//! `--features dev` only: environment variables that drive the front end without a keyboard,
//! for window captures. Compiled out of normal builds.
//!
//! - `SENTINEL_AUTO_CONTINUE_SECS=N`: N real seconds after the title moment starts, send
//!   `ContinueRequested` (once per title moment).
//! - `SENTINEL_AUTO_READY_SECS=N`: N s after the lobby first becomes ready, toggle ready (once).
//! - `SENTINEL_AUTO_RETURN_SECS=N`: N s after entering the game, go back to the menu (once).
//! - `SENTINEL_REDUCED_MOTION=1`: start with reduced motion.

use bevy::prelude::*;

use crate::events::messages::app::ReturnToMenuRequested;
use crate::events::messages::frontend::{ContinueRequested, TitleMomentStarted};
use crate::events::messages::lobby::ReadyToggleRequested;
use crate::logic::lobby::LOCAL_SLOT;
use crate::sdk::schedule::{AppState, HubIntro};
use crate::sdk::settings::AccessibilitySettings;

const AUTO_CONTINUE: &str = "SENTINEL_AUTO_CONTINUE_SECS";
const AUTO_READY: &str = "SENTINEL_AUTO_READY_SECS";
const AUTO_RETURN: &str = "SENTINEL_AUTO_RETURN_SECS";
const REDUCED_MOTION: &str = "SENTINEL_REDUCED_MOTION";

/// One delayed, one-shot automatic order.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct AutoStep {
    /// Delay from the trigger (real seconds); `None` = not requested.
    delay: Option<f32>,
    /// Real time the order is due.
    due_at: Option<f32>,
    /// Already sent (ready and return fire once per run).
    fired: bool,
}

impl AutoStep {
    fn from_env(name: &str) -> Self {
        let delay = std::env::var(name).ok().and_then(|value| value.trim().parse::<f32>().ok());
        Self { delay: delay.filter(|secs| secs.is_finite() && *secs >= 0.0), due_at: None, fired: false }
    }

    fn arm(&mut self, now: f32, once: bool) {
        if let Some(delay) = self.delay
            && !(once && self.fired)
        {
            self.due_at = Some(now + delay);
        }
    }

    /// True once when due.
    fn fire(&mut self, now: f32) -> bool {
        match self.due_at {
            Some(due) if now >= due => {
                self.due_at = None;
                self.fired = true;
                true
            }
            _ => false,
        }
    }
}

#[derive(Resource, Debug, Default)]
struct DevAutomation {
    continue_press: AutoStep,
    ready_toggle: AutoStep,
    menu_return: AutoStep,
}

pub(super) fn plugin(app: &mut App) {
    let automation = DevAutomation {
        continue_press: AutoStep::from_env(AUTO_CONTINUE),
        ready_toggle: AutoStep::from_env(AUTO_READY),
        menu_return: AutoStep::from_env(AUTO_RETURN),
    };
    info!(
        "dev automation: continue {:?} s, ready {:?} s, return {:?} s",
        automation.continue_press.delay, automation.ready_toggle.delay, automation.menu_return.delay
    );
    if std::env::var(REDUCED_MOTION).is_ok_and(|value| value.trim() == "1") {
        info!("dev automation: reduced motion on");
        app.insert_resource(AccessibilitySettings { reduced_motion: true, ..Default::default() });
    }
    app.insert_resource(automation)
        .add_systems(OnEnter(HubIntro::Ready), arm_ready)
        .add_systems(OnEnter(AppState::InGame), arm_return)
        .add_systems(Update, (arm_continue, fire_due_steps).chain());
}

fn arm_continue(
    time: Res<Time<Real>>,
    mut started: MessageReader<TitleMomentStarted>,
    mut automation: ResMut<DevAutomation>,
) {
    if started.read().count() > 0 {
        automation.continue_press.arm(time.elapsed_secs(), false);
    }
}

fn arm_ready(time: Res<Time<Real>>, mut automation: ResMut<DevAutomation>) {
    automation.ready_toggle.arm(time.elapsed_secs(), true);
}

fn arm_return(time: Res<Time<Real>>, mut automation: ResMut<DevAutomation>) {
    automation.menu_return.arm(time.elapsed_secs(), true);
}

fn fire_due_steps(
    time: Res<Time<Real>>,
    mut automation: ResMut<DevAutomation>,
    mut continues: MessageWriter<ContinueRequested>,
    mut ready: MessageWriter<ReadyToggleRequested>,
    mut to_menu: MessageWriter<ReturnToMenuRequested>,
) {
    let now = time.elapsed_secs();
    if automation.continue_press.fire(now) {
        info!("dev automation: continue");
        continues.write(ContinueRequested);
    }
    if automation.ready_toggle.fire(now) {
        info!("dev automation: ready");
        ready.write(ReadyToggleRequested { slot: LOCAL_SLOT });
    }
    if automation.menu_return.fire(now) {
        info!("dev automation: back to the menu");
        to_menu.write(ReturnToMenuRequested);
    }
}
