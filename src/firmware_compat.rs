//! Read-only JEDEC ID inspection of an FM-1 firmware package.

use crate::boards::FM1;
use crate::formats::{BOOT_AREA, Package, app_read, app_table, crc16, sha256_hex};
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipperRelease {
    V13,
    V131,
}

impl ClipperRelease {
    pub fn sha256(self) -> &'static str {
        match self {
            Self::V13 => "cb976dff03c73032d1265be2a925bf0ec703565096c03aba3c72a818ab4628f1",
            Self::V131 => "b29d53498a7bc40eb6d8409270b15b53576a6d116c2839217ac6210bf96e752a",
        }
    }

    pub fn detect(raw: &[u8]) -> Option<Self> {
        let digest = sha256_hex(raw);
        [Self::V13, Self::V131].into_iter().find(|release| release.sha256() == digest)
    }

    pub fn replacement(self, flash_id: u32) -> Option<Self> {
        (self == Self::V13 && flash_id == FM1.other_flash[0]).then_some(Self::V131)
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::V13 => "Clipper 1.3",
            Self::V131 => "Clipper 1.3.1",
        }
    }

    fn package_len(self) -> usize {
        match self {
            Self::V13 => 610_072,
            Self::V131 => 610_105,
        }
    }

    pub fn read_verified(self, path: &Path) -> Result<Vec<u8>, crate::ops::Error> {
        let io = |e| crate::ops::Error::Io(format!("cannot read {}: {e}", path.display()));
        let file = std::fs::File::open(path).map_err(io)?;
        let len = self.package_len();
        let mut raw = Vec::with_capacity(len);
        file.take(len as u64 + 1).read_to_end(&mut raw).map_err(io)?;
        if raw.len() == len && sha256_hex(&raw) == self.sha256() {
            Ok(raw)
        } else {
            Err(crate::ops::Error::Refused(format!(
                "{} does not match the SHA-256 of the tested {} release.", path.display(), self.title())))
        }
    }

    pub fn find_in(self, folder: &Path) -> Option<PathBuf> {
        std::fs::read_dir(folder).ok()?.flatten()
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
            .filter(|entry| entry.metadata().is_ok_and(|meta| meta.len() == self.package_len() as u64))
            .map(|entry| entry.path())
            .find(|path| path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("fwsc"))
                && self.read_verified(path).is_ok())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ChipIds {
    original: bool,
    newer: bool,
}

impl ChipIds {
    fn scan(data: &[u8]) -> Self {
        let contains = |id: u32| {
            let (little, big) = (id.to_le_bytes(), id.to_be_bytes());
            data.windows(4).any(|bytes| bytes == little || bytes == big)
        };
        Self { original: contains(FM1.flash_id), newer: contains(FM1.other_flash[0]) }
    }

    fn describe(self) -> &'static str {
        match (self.original, self.newer) {
            (true, false) => "original ID only (0x856014)",
            (false, true) => "newer ID only (0xB36014)",
            (true, true) => "both IDs (0x856014 and 0xB36014)",
            (false, false) => "neither ID found as a 32-bit constant",
        }
    }
}

pub struct Inspection {
    app: Option<ChipIds>,
    ota: Option<ChipIds>,
}

impl Inspection {
    pub fn read(package: &Package, key: u16) -> Self {
        let app = app_table(&package.flash, key).into_iter()
            .find(|entry| entry.name == "app.bin" && entry.attr == 0x82)
            .and_then(|entry| {
                let (offset, len) = (entry.addr as usize, entry.len as usize);
                let available = package.flash.len().checked_sub(BOOT_AREA)?;
                if len == 0 || offset.checked_add(len)? > available {
                    return None;
                }
                let decoded = app_read(&package.flash, BOOT_AREA, offset, len, key);
                (decoded.len() == len && crc16(&decoded) == entry.data_crc).then(|| ChipIds::scan(&decoded))
            });
        let ota = package.files.get("ota.bin").map(|(_, _, bytes)| ChipIds::scan(bytes));
        Self { app, ota }
    }

    pub fn evidence(&self) -> [String; 2] {
        [format!("app.bin: {}", self.app.map_or("missing or could not decrypt and verify it", ChipIds::describe)),
         format!("ota.bin (as packaged): {}", self.ota.map_or("absent", ChipIds::describe))]
    }

    pub fn has_newer_chip_concern(&self, flash_id: u32) -> bool {
        // A loader's references say nothing about whether the installed app can save.
        flash_id == FM1.other_flash[0] && self.app.is_some_and(|ids| ids.original && !ids.newer)
    }
}

pub const LIMITATION: &str = "Static scan only. A chip ID in the bytes does not prove that the firmware accepts it. The compiler may encode checks without a literal ID.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_either_byte_order_and_requires_a_full_constant() {
        let mut binary = vec![0xFF, 0x85, 0x60, 0x14, 0xFF];
        assert_eq!(ChipIds::scan(&binary), ChipIds { original: false, newer: false });
        binary.extend(FM1.flash_id.to_le_bytes());
        assert_eq!(ChipIds::scan(&binary), ChipIds { original: true, newer: false });
        binary.extend(FM1.other_flash[0].to_be_bytes());
        assert_eq!(ChipIds::scan(&binary), ChipIds { original: true, newer: true });
    }
}
