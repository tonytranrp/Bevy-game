//! The save envelope: a small text header in front of the RON payload, so a file can be checked before a
//! single payload byte is trusted (and read by a person in a text editor).
//!
//! ```text
//! SENTINELSAVE 1                  magic + envelope format version
//! kind: game                      what the payload is (game, settings, ...)
//! payload_version: 1              schema version of the payload (migrated on load)
//! game_version: 0.1.0             the build that wrote it (information only)
//! payload_length: 1234            payload bytes after the blank line
//! fnv1a64: 0123456789abcdef       checksum of every byte above this line plus the payload
//!                                 (blank line)
//! <payload: RON text>
//! ```
//!
//! Reading checks, in order: size limit, magic, envelope version (newer -> `UnsupportedVersion`), header
//! fields, payload length (shorter = truncated), checksum, kind; the payload version is returned for the
//! migration chain (`migrate.rs`). Every failure is a typed [`StorageError`]; nothing panics.

use std::fmt::Write as _;

use super::checksum::Fnv1a64;
use super::error::StorageError;

/// First word of every save file.
pub const MAGIC: &str = "SENTINELSAVE";
/// Envelope format this build reads and writes.
pub const ENVELOPE_VERSION: u32 = 1;
/// Longest header accepted (bytes before the blank line).
const MAX_HEADER_BYTES: usize = 1024;
/// The checksum line's key (the checksum covers every byte before this line, plus the payload).
const CHECKSUM_KEY: &str = "fnv1a64";

/// What the header says about a payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvelopeInfo {
    /// Payload kind, e.g. `game`.
    pub kind: String,
    /// Payload schema version.
    pub payload_version: u32,
    /// The game build that wrote the file.
    pub game_version: String,
}

/// Wraps `payload` in an envelope.
pub fn seal(kind: &str, payload_version: u32, game_version: &str, payload: &[u8]) -> Vec<u8> {
    let mut head = String::new();
    // Writing into a String cannot fail.
    let _ = writeln!(head, "{MAGIC} {ENVELOPE_VERSION}");
    let _ = writeln!(head, "kind: {kind}");
    let _ = writeln!(head, "payload_version: {payload_version}");
    let _ = writeln!(head, "game_version: {game_version}");
    let _ = writeln!(head, "payload_length: {}", payload.len());
    let mut hasher = Fnv1a64::default();
    hasher.update(head.as_bytes());
    hasher.update(payload);
    let _ = writeln!(head, "{CHECKSUM_KEY}: {:016x}", hasher.finish());
    head.push('\n');
    let mut bytes = head.into_bytes();
    bytes.extend_from_slice(payload);
    bytes
}

fn corrupt(reason: impl Into<String>) -> StorageError {
    StorageError::Corrupt { reason: reason.into() }
}

/// The value of `key: value` in `line`, if the key matches.
fn field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.strip_prefix(key)?.strip_prefix(": ")
}

/// Checks the envelope of `bytes` (see the module doc) and returns its header and payload.
pub fn open<'a>(bytes: &'a [u8], expected_kind: &str) -> Result<(EnvelopeInfo, &'a [u8]), StorageError> {
    let search = bytes.get(..bytes.len().min(MAX_HEADER_BYTES + 2)).unwrap_or(bytes);
    let Some(end) = search.windows(2).position(|pair| pair == b"\n\n") else {
        return Err(corrupt(if bytes.starts_with(MAGIC.as_bytes()) {
            "the header is cut off"
        } else {
            "not a save file"
        }));
    };
    let (Some(head_bytes), Some(payload)) = (bytes.get(..=end), bytes.get(end + 2..)) else {
        return Err(corrupt("the header is cut off"));
    };
    let head = std::str::from_utf8(head_bytes).map_err(|_| corrupt("the header is not text"))?;
    let mut lines = head.lines();
    let first = lines.next().unwrap_or_default();
    let Some(version) = first.strip_prefix(MAGIC).and_then(|rest| rest.strip_prefix(' ')) else {
        return Err(corrupt("not a save file"));
    };
    let envelope: u32 = version.parse().map_err(|_| corrupt("bad envelope version"))?;
    if envelope != ENVELOPE_VERSION {
        return Err(StorageError::UnsupportedVersion { found: envelope, supported: ENVELOPE_VERSION });
    }

    let (mut kind, mut payload_version, mut game_version, mut length, mut checksum) = (None, None, None, None, None);
    let mut covered = first.len() + 1;
    for line in lines {
        if let Some(value) = field(line, CHECKSUM_KEY) {
            // Exactly as written: 16 lower-case hex digits. The checksum line is not covered by itself, so a looser
            // parse (upper case, a leading '+') would let a damaged digit through.
            let canonical =
                value.len() == 16 && value.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
            if !canonical {
                return Err(corrupt("bad checksum field"));
            }
            checksum = Some(u64::from_str_radix(value, 16).map_err(|_| corrupt("bad checksum field"))?);
            break;
        }
        covered += line.len() + 1;
        if let Some(value) = field(line, "kind") {
            kind = Some(value.to_owned());
        } else if let Some(value) = field(line, "payload_version") {
            payload_version = Some(value.parse::<u32>().map_err(|_| corrupt("bad payload version"))?);
        } else if let Some(value) = field(line, "game_version") {
            game_version = Some(value.to_owned());
        } else if let Some(value) = field(line, "payload_length") {
            length = Some(value.parse::<usize>().map_err(|_| corrupt("bad payload length"))?);
        }
        // Unknown header lines (a newer build's extras) are covered by the checksum and otherwise ignored.
    }
    let (Some(kind), Some(payload_version), Some(game_version), Some(length), Some(checksum)) =
        (kind, payload_version, game_version, length, checksum)
    else {
        return Err(corrupt("the header is incomplete"));
    };
    if payload.len() < length {
        return Err(corrupt(format!("truncated: {} of {length} payload bytes", payload.len())));
    }
    if payload.len() > length {
        return Err(corrupt("unexpected bytes after the payload"));
    }
    let mut hasher = Fnv1a64::default();
    hasher.update(head_bytes.get(..covered).unwrap_or(head_bytes));
    hasher.update(payload);
    if hasher.finish() != checksum {
        return Err(corrupt("checksum mismatch"));
    }
    if kind != expected_kind {
        return Err(corrupt(format!("this is a {kind} file, not a {expected_kind} file")));
    }
    Ok((EnvelopeInfo { kind, payload_version, game_version }, payload))
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    const PAYLOAD: &[u8] = b"(version: 1, data: \"hello\")";

    #[test]
    fn seal_then_open() {
        let bytes = seal("game", 3, "0.1.0", PAYLOAD);
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.starts_with("SENTINELSAVE 1\nkind: game\npayload_version: 3\n"), "{text}");
        let (info, payload) = open(&bytes, "game").expect("valid");
        assert_eq!(
            info,
            EnvelopeInfo { kind: "game".to_owned(), payload_version: 3, game_version: "0.1.0".to_owned() }
        );
        assert_eq!(payload, PAYLOAD);
        let empty = seal("game", 1, "0.1.0", b"");
        assert_eq!(open(&empty, "game").map(|(_, payload)| payload.len()), Ok(0));
    }

    #[test]
    fn each_failure_has_its_error() {
        let bytes = seal("game", 1, "0.1.0", PAYLOAD);
        let corrupt =
            |result: Result<(EnvelopeInfo, &[u8]), StorageError>| matches!(result, Err(StorageError::Corrupt { .. }));
        assert!(corrupt(open(b"", "game")));
        assert!(corrupt(open(b"hello world\n\n", "game")), "not a save");
        assert!(corrupt(open(&bytes, "settings")), "wrong kind");
        let truncated = bytes.get(..bytes.len() - 3).expect("shorter");
        assert!(
            matches!(open(truncated, "game"), Err(StorageError::Corrupt { reason }) if reason.starts_with("truncated"))
        );
        let mut longer = bytes.clone();
        longer.push(b'x');
        assert!(corrupt(open(&longer, "game")));
        let newer = String::from_utf8_lossy(&bytes).replacen("SENTINELSAVE 1", "SENTINELSAVE 2", 1);
        assert_eq!(open(newer.as_bytes(), "game"), Err(StorageError::UnsupportedVersion { found: 2, supported: 1 }));
        let header_only = bytes.get(..20).expect("prefix");
        assert!(corrupt(open(header_only, "game")), "cut inside the header");
        // Regression (found by the proptest below): an upper-case or '+'-prefixed checksum must not parse.
        let text = String::from_utf8_lossy(&bytes).into_owned();
        let digits =
            text.split("fnv1a64: ").nth(1).and_then(|rest| rest.get(..16)).expect("checksum digits").to_owned();
        if digits.chars().any(|c| c.is_ascii_alphabetic()) {
            assert!(corrupt(open(text.replacen(&digits, &digits.to_uppercase(), 1).as_bytes(), "game")));
        }
        let plus = format!("+{}", digits.get(1..).expect("tail"));
        assert!(corrupt(open(text.replacen(&digits, &plus, 1).as_bytes(), "game")));
        let missing = String::from_utf8_lossy(&bytes).replacen("game_version: 0.1.0\n", "", 1);
        assert!(corrupt(open(missing.as_bytes(), "game")), "missing field");
        let mut huge_header = b"SENTINELSAVE 1\n".to_vec();
        huge_header.extend(std::iter::repeat_n(b'x', 4096));
        assert!(corrupt(open(&huge_header, "game")));
    }

    proptest! {
        /// Any single flipped byte anywhere in the file is caught (as corrupt, or as an unsupported envelope when
        /// the flip lands on the version digit), never accepted.
        #[test]
        fn a_flipped_byte_is_always_caught(payload in prop::collection::vec(any::<u8>(), 0..300), at in any::<prop::sample::Index>(), flip in 1u8..=255) {
            let bytes = seal("game", 1, "0.1.0", &payload);
            let mut damaged = bytes.clone();
            let index = at.index(damaged.len());
            if let Some(byte) = damaged.get_mut(index) {
                *byte ^= flip;
            }
            prop_assert!(open(&damaged, "game").is_err(), "flip at {index} accepted");
        }

        /// Arbitrary bytes never panic the reader (they are refused, or are a valid envelope by luck).
        #[test]
        fn arbitrary_bytes_never_panic(bytes in prop::collection::vec(any::<u8>(), 0..600)) {
            let _ = open(&bytes, "game");
        }

        /// A header-shaped prefix with arbitrary text after it never panics either (the parser's edge cases).
        #[test]
        fn arbitrary_headers_never_panic(tail in "[ -~\n]{0,300}") {
            let text = format!("SENTINELSAVE 1\n{tail}");
            let _ = open(text.as_bytes(), "game");
        }

        /// A file cut anywhere (a half-written file) is refused, never read as a shorter valid one.
        #[test]
        fn a_cut_file_is_always_refused(payload in prop::collection::vec(any::<u8>(), 0..300), at in any::<prop::sample::Index>()) {
            let bytes = seal("game", 1, "0.1.0", &payload);
            let cut = at.index(bytes.len());
            prop_assert!(open(bytes.get(..cut).unwrap_or_default(), "game").is_err(), "cut at {} accepted", cut);
        }

        #[test]
        fn any_payload_round_trips(payload in prop::collection::vec(any::<u8>(), 0..2000), version in 0u32..100) {
            let bytes = seal("settings", version, "9.9.9", &payload);
            let (info, back) = open(&bytes, "settings").expect("valid");
            prop_assert_eq!(info.payload_version, version);
            prop_assert_eq!(back, payload.as_slice());
        }
    }
}
