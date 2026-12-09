//! Save storage: crash-safe files with a checked envelope (native file system; a browser backend would be a
//! second implementation of `file.rs` behind the same calls).
//!
//! - `envelope.rs`: magic, versions, length and FNV-1a checksum in front of the RON payload.
//! - `checksum.rs`: FNV-1a 64.
//! - `file.rs`: atomic write (tmp + sync + rename, rotating backups) and verified read with backup fallback.
//! - `migrate.rs`: the payload upgrade chain.
//! - `paths.rs`: `SaveRoot`, `SettingsRoot`, the app folder name.
//! - `error.rs`: `StorageError`.
//!
//! Every call here blocks: run them on `IoTaskPool` (saves) or once at startup (the small settings file).

pub mod checksum;
pub mod envelope;
pub mod error;
pub mod file;
#[cfg(test)]
mod file_tests;
pub mod migrate;
pub mod paths;

pub use error::StorageError;
pub use paths::{SaveRoot, SettingsRoot};
