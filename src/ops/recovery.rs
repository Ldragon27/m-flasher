//! A durable record of a native FM-1 install, keyed by the flash chip's UID.

use super::{Error, Plan, Session, create_dirs, create_new, give_to_sudo_user, json_text, refuse, sync_dir, write_synced};
use crate::boards::FLASH_SIZE;
use crate::formats::{BOOT_AREA, SECTOR, sha256_hex};
use crate::jl::Flash;
use std::fs::{self, File, OpenOptions};
use std::io::ErrorKind::NotFound;
use std::path::{Path, PathBuf};

pub(super) struct Journal {
    path: PathBuf,
    unit: String,
    chip: u32,
}

pub(super) struct Pending {
    backup: PathBuf,
    before: String,
    after: String,
    sectors: Vec<usize>,
}

fn hex(s: &str, len: usize) -> bool {
    s.len() == len && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn io(path: &Path, e: std::io::Error) -> Error {
    Error::Io(format!("Recovery files at {}: {e}", path.display()))
}

impl Journal {
    pub(super) fn for_unit<F: Flash>(session: &Session<F>) -> Option<Self> {
        let unit = session.unit_id.as_ref()?.to_ascii_lowercase();
        if !hex(&unit, 16) || unit == "0000000000000000" || unit == "ffffffffffffffff" {
            return None;
        }
        Some(Self {
            path: session.backup_dir.join(format!(".fm1-{unit}.pending")),
            unit,
            chip: session.dev.flash_id(),
        })
    }

    fn dir(&self) -> &Path {
        self.path.parent().unwrap()
    }

    // Keep the lock file in place so two processes can never lock different
    // files for the same unit. The OS releases the lock if the process exits.
    pub(super) fn lock(&self) -> Result<File, Error> {
        create_dirs(self.dir()).map_err(|e| io(self.dir(), e))?;
        let path = self.path.with_extension("lock");
        let file = OpenOptions::new().read(true).write(true).create(true).truncate(false)
            .open(&path).map_err(|e| io(&path, e))?;
        file.try_lock().map_err(|e| Error::Io(format!("cannot lock {}: {e}", path.display())))?;
        give_to_sudo_user(&path);
        Ok(file)
    }

    pub(super) fn load(&self) -> Result<Option<Pending>, Error> {
        let text = match fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(e) if e.kind() == NotFound => return Ok(None),
            Err(e) => return Err(io(&self.path, e)),
        };
        let invalid = || Error::Refused(format!("invalid recovery record at {}", self.path.display()));
        let lines: Vec<_> = text.lines().collect();
        let ["m-flasher-fm1-install-v1", unit, chip, name, before, after, sectors] = lines.as_slice() else {
            return Err(invalid());
        };
        if *unit != self.unit || u32::from_str_radix(chip, 16).ok() != Some(self.chip)
            || !name.ends_with(".bin") || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
            || !hex(before, 64) || !hex(after, 64) || before == after
        {
            return Err(invalid());
        }
        let mut offsets = Vec::new();
        for sector in sectors.split(',') {
            let offset = usize::from_str_radix(sector, 16).map_err(|_| invalid())?;
            if !(BOOT_AREA..FLASH_SIZE).contains(&offset) || offset % SECTOR != 0
                || offsets.last().is_some_and(|&last| last >= offset)
            {
                return Err(invalid());
            }
            offsets.push(offset);
        }
        Ok(Some(Pending {
            backup: self.dir().join(name),
            before: before.to_string(),
            after: after.to_string(),
            sectors: offsets,
        }))
    }

    pub(super) fn begin(&self, backup: &Path, current: &[u8], plan: &Plan) -> Result<(), Error> {
        let name = backup.file_name().and_then(|s| s.to_str());
        let Some(name) = name.filter(|_| backup.parent() == Some(self.dir())) else {
            return refuse("the recovery backup must be in the active backup folder");
        };
        let before = sha256_hex(current);
        self.checked_backup(backup, &before)?;
        let sectors = plan.sectors.iter().map(|offset| format!("{offset:x}")).collect::<Vec<_>>().join(",");
        let record = format!("m-flasher-fm1-install-v1\n{}\n{:06x}\n{name}\n{before}\n{}\n{sectors}\n",
                             self.unit, self.chip, sha256_hex(&plan.target));
        let temp = self.path.with_extension("tmp");
        match fs::remove_file(&temp) {
            Ok(()) => (),
            Err(e) if e.kind() == NotFound => (),
            Err(e) => return Err(io(&temp, e)),
        }
        write_synced(&temp, create_new(&temp).map_err(|e| io(&temp, e))?, record.as_bytes())?;
        give_to_sudo_user(&temp);
        fs::rename(&temp, &self.path).map_err(|e| io(&self.path, e))?;
        sync_dir(self.dir()).map_err(|e| io(self.dir(), e))
    }

    pub(super) fn clear(&self) -> Result<(), Error> {
        fs::remove_file(&self.path).and_then(|()| sync_dir(self.dir())).map_err(|e| io(&self.path, e))
    }

    fn checked_backup(&self, path: &Path, expected: &str) -> Result<Vec<u8>, Error> {
        let data = fs::read(path).map_err(|e| io(path, e))?;
        let sidecar = path.with_extension("json");
        let json = fs::read_to_string(&sidecar).map_err(|e| io(&sidecar, e))?;
        if data.len() != FLASH_SIZE || sha256_hex(&data) != expected
            || !json_text(&json, "sha256").is_some_and(|s| s.eq_ignore_ascii_case(expected))
            || !json_text(&json, "unit id").is_some_and(|s| s.eq_ignore_ascii_case(&self.unit))
        {
            return refuse(format!("recovery backup {} failed its size, SHA-256 or unit ID check", path.display()));
        }
        Ok(data)
    }

    pub(super) fn plan(&self, current: &[u8]) -> Result<Option<Plan>, Error> {
        let Some(pending) = self.load()? else { return Ok(None) };
        if pending.is_settled(current) {
            return Ok(None);
        }
        let data = self.checked_backup(&pending.backup, &pending.before)?;
        let allowed = pending.sectors.iter().map(|&offset| (offset, offset + SECTOR)).collect();
        let mut plan = Plan::new("Restore interrupted FM-1 install".into(), current, data, allowed,
            vec![format!("Verified same-unit backup: {}", pending.backup.display()),
                 "Restores the pre-install image within the sectors the interrupted install could have changed.".into()], vec![])
            .map_err(|e| Error::Refused(format!("cannot plan interrupted-install recovery: {e}")))?;
        plan.recovery_backup = Some(pending.backup);
        Ok(Some(plan))
    }
}

impl Pending {
    pub(super) fn is_settled(&self, current: &[u8]) -> bool {
        let digest = sha256_hex(current);
        digest == self.before || digest == self.after
    }
}
