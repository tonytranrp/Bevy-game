//! Region presentation (planned): one folder per region (`verdant_valley/`, ...) that spawns its zone scenes,
//! water and ambience when `RegionEntered` arrives, attaches visuals to the logic data entities
//! (`TeleportPad`, `EnergySite`, `ResourceNode`, `RefineStation` via `On<Add<..>>`), places the player at
//! `RegionEntered.at` / `LocalTeleportCompleted.at`, and sends `TeleportPadEntered` from pad sensors.
//! Everything spawned carries `RegionScoped`. Design: `Design/Environment Design/03` and `06`.
//!
//! Stub: no code yet.
