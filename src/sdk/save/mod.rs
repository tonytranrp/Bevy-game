//! Save games: versioned DTOs (`dto/`), the save policy (`policy.rs`, `save.ron`) and crash-safe storage (`storage/`: envelope, checksum, atomic writes,
//! backups, migrations, paths). The rules that capture, write, read and restore a game live in `logic/save`;
//! settings persistence uses the same storage (`sdk/settings/persist.rs`).

pub mod dto;
pub mod policy;
pub mod storage;

pub use policy::SavePolicy;
