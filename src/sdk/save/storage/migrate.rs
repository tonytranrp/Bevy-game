//! The payload migration chain: an ordered list of pure upgrade steps, each turning the RON text of version `n`
//! into the RON text of version `n + 1` (through its own typed DTOs). Loading walks the chain from the file's
//! payload version to the current one, then decodes the current DTO. A missing step is an error, never a guess;
//! a version above the current one is `UnsupportedVersion`.
//!
//! Only version 1 of every payload exists today, so the shipped chains are empty; the tests prove the
//! framework with a synthetic V0 -> V1 step.

use super::error::StorageError;

/// One upgrade step: payload text of version `from` -> text of version `from + 1`.
#[derive(Debug, Clone, Copy)]
pub struct Migration {
    pub from: u32,
    pub upgrade: fn(&str) -> Result<String, String>,
}

/// Brings `text` (payload version `found`) up to `current` through `chain`.
pub fn migrate(found: u32, current: u32, text: &str, chain: &[Migration]) -> Result<String, StorageError> {
    if found > current {
        return Err(StorageError::UnsupportedVersion { found, supported: current });
    }
    let mut version = found;
    let mut text = text.to_owned();
    while version < current {
        let Some(step) = chain.iter().find(|step| step.from == version) else {
            return Err(StorageError::Corrupt { reason: format!("no upgrade from payload version {version}") });
        };
        text = (step.upgrade)(&text)
            .map_err(|reason| StorageError::Corrupt { reason: format!("upgrade from version {version}: {reason}") })?;
        version += 1;
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[expect(clippy::unnecessary_wraps, reason = "must have the `Migration::upgrade` signature")]
    fn double(text: &str) -> Result<String, String> {
        Ok(format!("{text}{text}"))
    }

    fn fail(_: &str) -> Result<String, String> {
        Err("bad data".to_owned())
    }

    #[test]
    fn walks_the_chain_in_order() {
        let chain = [Migration { from: 1, upgrade: double }, Migration { from: 0, upgrade: double }];
        assert_eq!(migrate(0, 2, "a", &chain).as_deref(), Ok("aaaa"));
        assert_eq!(migrate(1, 2, "a", &chain).as_deref(), Ok("aa"));
        assert_eq!(migrate(2, 2, "a", &chain).as_deref(), Ok("a"), "current: untouched");
        assert_eq!(migrate(3, 2, "a", &chain), Err(StorageError::UnsupportedVersion { found: 3, supported: 2 }));
        assert!(matches!(migrate(0, 2, "a", &[]), Err(StorageError::Corrupt { .. })), "missing step");
        assert!(matches!(
            migrate(0, 1, "a", &[Migration { from: 0, upgrade: fail }]),
            Err(StorageError::Corrupt { .. })
        ));
    }
}
