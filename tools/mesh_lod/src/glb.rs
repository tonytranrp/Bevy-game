//! The GLB container (glTF 2.0 binary): a 12-byte header, a JSON chunk and an optional BIN chunk.
//! Reading keeps the JSON as a `serde_json::Value` (unknown fields pass through to the output);
//! writing pads both chunks to 4 bytes as the spec requires.

use serde_json::Value;

use crate::LodError;

const MAGIC: &[u8; 4] = b"glTF";
const VERSION: u32 = 2;
const CHUNK_JSON: u32 = 0x4E4F_534A;
const CHUNK_BIN: u32 = 0x004E_4942;

/// A parsed GLB: its JSON document and binary chunk.
#[derive(Debug, Clone)]
pub struct Glb {
    pub json: Value,
    pub bin: Vec<u8>,
}

fn read_u32(bytes: &[u8], at: usize) -> Result<u32, LodError> {
    let slice = bytes.get(at..at + 4).ok_or_else(|| LodError::Format(format!("truncated GLB at byte {at}")))?;
    let mut word = [0u8; 4];
    word.copy_from_slice(slice);
    Ok(u32::from_le_bytes(word))
}

fn usize_of(value: u32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

/// Parses a GLB file's bytes.
pub fn parse(bytes: &[u8]) -> Result<Glb, LodError> {
    if bytes.get(..4) != Some(MAGIC.as_slice()) {
        return Err(LodError::Format("not a GLB file (no glTF magic)".to_owned()));
    }
    let version = read_u32(bytes, 4)?;
    if version != VERSION {
        return Err(LodError::Format(format!("GLB version {version} (only 2 is supported)")));
    }
    let total = usize_of(read_u32(bytes, 8)?).min(bytes.len());
    let mut at = 12;
    let mut json = None;
    let mut bin = Vec::new();
    while at + 8 <= total {
        let length = usize_of(read_u32(bytes, at)?);
        let kind = read_u32(bytes, at + 4)?;
        let body = bytes
            .get(at + 8..at + 8 + length)
            .ok_or_else(|| LodError::Format(format!("chunk at byte {at} runs past the end")))?;
        match kind {
            CHUNK_JSON => {
                let text = std::str::from_utf8(body)
                    .map_err(|error| LodError::Format(format!("JSON chunk is not UTF-8: {error}")))?;
                json = Some(
                    serde_json::from_str(text.trim_end_matches([' ', '\0']))
                        .map_err(|error| LodError::Format(format!("JSON chunk: {error}")))?,
                );
            }
            CHUNK_BIN if bin.is_empty() => bin = body.to_vec(),
            _ => {}
        }
        at += 8 + length;
    }
    let json = json.ok_or_else(|| LodError::Format("GLB has no JSON chunk".to_owned()))?;
    Ok(Glb { json, bin })
}

fn pad_to_4(bytes: &mut Vec<u8>, fill: u8) {
    while !bytes.len().is_multiple_of(4) {
        bytes.push(fill);
    }
}

fn push_u32(out: &mut Vec<u8>, value: usize) -> Result<(), LodError> {
    let value = u32::try_from(value).map_err(|_| LodError::Format("GLB larger than 4 GiB".to_owned()))?;
    out.extend_from_slice(&value.to_le_bytes());
    Ok(())
}

/// Encodes a GLB. The JSON's `buffers[0].byteLength` must already match `bin` (see `write::finish`).
pub fn encode(glb: &Glb) -> Result<Vec<u8>, LodError> {
    let mut json = serde_json::to_vec(&glb.json).map_err(|error| LodError::Format(format!("JSON: {error}")))?;
    pad_to_4(&mut json, b' ');
    let mut bin = glb.bin.clone();
    pad_to_4(&mut bin, 0);
    let has_bin = !bin.is_empty();
    let total = 12 + 8 + json.len() + if has_bin { 8 + bin.len() } else { 0 };
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    push_u32(&mut out, total)?;
    push_u32(&mut out, json.len())?;
    out.extend_from_slice(&CHUNK_JSON.to_le_bytes());
    out.extend_from_slice(&json);
    if has_bin {
        push_u32(&mut out, bin.len())?;
        out.extend_from_slice(&CHUNK_BIN.to_le_bytes());
        out.extend_from_slice(&bin);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_json_and_bin() {
        let glb = Glb { json: serde_json::json!({"asset": {"version": "2.0"}, "x": [1, 2]}), bin: vec![1, 2, 3, 4, 5] };
        let bytes = encode(&glb).unwrap();
        assert_eq!(bytes.len() % 4, 0);
        let back = parse(&bytes).unwrap();
        assert_eq!(back.json, glb.json);
        assert_eq!(&back.bin[..5], &glb.bin[..]);
        assert!(back.bin[5..].iter().all(|byte| *byte == 0), "padding");
    }

    #[test]
    fn rejects_non_glb() {
        assert!(parse(b"version https://git-lfs.github.com/spec/v1").is_err());
        assert!(parse(b"glTF").is_err());
    }
}
