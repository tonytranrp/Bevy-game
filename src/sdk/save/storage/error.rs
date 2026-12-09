//! [`StorageError`]: why a save or settings file could not be written or read. The `Display` texts are short
//! and lower-case, so they read well after "Cannot load slot 1: ...".

use std::fmt;
use std::io;

/// Why a storage operation failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StorageError {
    /// There is no such file.
    NotFound,
    /// The file is damaged or not what it should be (bad magic, cut short, checksum mismatch, bad payload).
    Corrupt { reason: String },
    /// Written by a newer build (envelope or payload version); never guessed at, never overwritten silently.
    UnsupportedVersion { found: u32, supported: u32 },
    /// The operating system refused (permissions, disk full, ...).
    Io { kind: io::ErrorKind },
    /// No folder to store files in (the platform has no data or config directory).
    NoStorage,
}

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound => f.write_str("there is no save there"),
            Self::Corrupt { reason } => write!(f, "the file is damaged ({reason})"),
            Self::UnsupportedVersion { found, supported } => {
                write!(
                    f,
                    "the file is from a newer version of the game (format {found}, this build reads up to {supported})"
                )
            }
            Self::Io { kind } => write!(f, "the disk refused ({kind})"),
            Self::NoStorage => f.write_str("there is no folder to store files in"),
        }
    }
}

impl std::error::Error for StorageError {}

impl From<io::Error> for StorageError {
    fn from(error: io::Error) -> Self {
        if error.kind() == io::ErrorKind::NotFound { Self::NotFound } else { Self::Io { kind: error.kind() } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn io_errors_map_and_texts_read_well() {
        assert_eq!(StorageError::from(io::Error::from(io::ErrorKind::NotFound)), StorageError::NotFound);
        assert_eq!(
            StorageError::from(io::Error::from(io::ErrorKind::PermissionDenied)),
            StorageError::Io { kind: io::ErrorKind::PermissionDenied }
        );
        for error in [
            StorageError::NotFound,
            StorageError::Corrupt { reason: "checksum mismatch".to_owned() },
            StorageError::UnsupportedVersion { found: 2, supported: 1 },
            StorageError::Io { kind: io::ErrorKind::PermissionDenied },
            StorageError::NoStorage,
        ] {
            let text = error.to_string();
            assert!(text.chars().next().is_some_and(char::is_lowercase) && !text.ends_with('.'), "{text}");
        }
    }
}
