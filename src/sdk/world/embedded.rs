//! Moved to [`crate::sdk::assets::embedded`] (the one embedded-config loader, contract C4).
//!
//! This shim keeps every old path (`sdk::world::embedded::{EmbeddedData, DataError, install}`)
//! resolving while the infra branches merge; the infra final pass removes it and updates the
//! imports.

pub use crate::sdk::assets::embedded::*;
