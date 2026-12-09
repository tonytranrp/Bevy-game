//! Teleports and region travel (plan s6): fade + instant cut + short settle. The world logic reports
//! `LocalTeleportCompleted` and `RegionEntered`; the camera answers with `CameraCutRequested` (the cut
//! resets the springs and the TAA history, then settles for `blends.cut_settle_s`). The fade overlay is a
//! STUB until the UI fade exists (`scene/camera/fade.rs`).

use bevy::prelude::*;

use crate::events::messages::camera::CameraCutRequested;
use crate::events::messages::world::{LocalTeleportCompleted, RegionEntered};

/// What the camera does for one kind of travel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TravelResponse {
    pub cut: bool,
    /// Fade to black and back around the cut (STUB: false until the overlay exists).
    pub fade: bool,
}

/// The kinds of travel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Travel {
    LocalTeleport,
    RegionEntered,
}

/// Pure: the response to a travel.
pub fn travel_response(travel: Travel) -> TravelResponse {
    match travel {
        Travel::LocalTeleport | Travel::RegionEntered => TravelResponse { cut: true, fade: false },
    }
}

/// `CameraSet::Input`: travel facts -> one cut order per frame.
pub fn cut_on_travel(
    mut teleports: MessageReader<LocalTeleportCompleted>,
    mut entered: MessageReader<RegionEntered>,
    mut cuts: MessageWriter<CameraCutRequested>,
) {
    let travels = teleports.read().map(|_| Travel::LocalTeleport).chain(entered.read().map(|_| Travel::RegionEntered));
    if travels.map(travel_response).any(|response| response.cut) {
        cuts.write(CameraCutRequested);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_travel_cuts() {
        assert!(travel_response(Travel::LocalTeleport).cut);
        assert!(travel_response(Travel::RegionEntered).cut);
        assert!(!travel_response(Travel::RegionEntered).fade, "fade overlay not built yet");
    }
}
