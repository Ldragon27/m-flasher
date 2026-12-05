//! Offline recipe generated from the official Clipper 1.3 and 1.3.1 releases.

use crate::firmware_compat::ClipperRelease::{V13, V131};
use crate::formats::sha256_hex;
use crate::ops::Error;
use std::io::Read;
use std::path::{Path, PathBuf};

pub const DELTA_FILE: &str = "clipper-1.3-to-1.3.1.delta";
const DELTA_LEN: usize = 363_833;
const DELTA_SHA: &str = "4474757ad1b1d1b044b7f2c2bfefa851f1c266f8433da12400f4155256383555";
const MAGIC: &[u8] = b"MFLASH-D1";

pub fn prepare_clipper(source: &Path, folder: &Path) -> Result<Option<PathBuf>, Error> {
    let path = folder.join(DELTA_FILE);
    let metadata = match std::fs::metadata(&path) {
        Ok(metadata) => metadata,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(Error::Io(format!("Cannot inspect {}: {e}", path.display()))),
    };
    let invalid = || Error::Refused(format!("{} does not match the reviewed Clipper delta SHA-256.", path.display()));
    if !metadata.is_file() || metadata.len() != DELTA_LEN as u64 {
        return Err(invalid());
    }
    let io = |e| Error::Io(format!("Cannot read {}: {e}", path.display()));
    let mut patch = Vec::with_capacity(DELTA_LEN);
    std::fs::File::open(&path).map_err(io)?.take(DELTA_LEN as u64 + 1)
        .read_to_end(&mut patch).map_err(io)?;
    if sha256_hex(&patch) != DELTA_SHA {
        return Err(invalid());
    }

    let old = V13.read_verified(source)?;
    let output = apply_delta(&old, &patch, V131.package_len())
        .ok_or_else(|| Error::Refused("The Clipper delta could not reconstruct the expected package.".into()))?;
    V131.save_verified(folder, &output).map(Some)
}

// Each instruction is either a length-prefixed literal or a source offset
// and length. Integers are four bytes in little-endian order.
fn apply_delta(source: &[u8], patch: &[u8], size: usize) -> Option<Vec<u8>> {
    fn number(input: &mut &[u8]) -> Option<usize> {
        let (bytes, rest) = input.split_at_checked(4)?;
        *input = rest;
        usize::try_from(u32::from_le_bytes(bytes.try_into().ok()?)).ok()
    }

    let mut input = patch.strip_prefix(MAGIC)?;
    let mut output = Vec::with_capacity(size);
    while let Some((&op, tail)) = input.split_first() {
        input = tail;
        let bytes = match op {
            0 => {
                let len = number(&mut input)?;
                let (literal, tail) = input.split_at_checked(len)?;
                input = tail;
                literal
            }
            1 => {
                let offset = number(&mut input)?;
                let len = number(&mut input)?;
                source.get(offset..offset.checked_add(len)?)?
            }
            _ => return None,
        };
        if bytes.len() > size - output.len() {
            return None;
        }
        output.extend_from_slice(bytes);
    }
    (output.len() == size).then_some(output)
}
