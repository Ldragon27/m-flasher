//! Runs the existing Clipper autosave scenario against an exact release.

use crate::boards::FM1;
use crate::formats::sha256_hex;
use std::path::Path;
use std::process::Command;

const SCENARIO: &str = include_str!("../scripts/test-clipper-autosave.py");
const CLIPPER_13: &str = "cb976dff03c73032d1265be2a925bf0ec703565096c03aba3c72a818ab4628f1";
const CLIPPER_131: &str = "b29d53498a7bc40eb6d8409270b15b53576a6d116c2839217ac6210bf96e752a";
pub const UNSUPPORTED: &str = "No autosave scenario covers this exact firmware package and chip.";

#[derive(Clone, Copy, Debug)]
pub enum Chip {
    Puya,
    Ucun,
}

impl Chip {
    pub fn from_jedec(id: u32) -> Option<Self> {
        if id == FM1.flash_id {
            Some(Self::Puya)
        } else if FM1.other_flash.contains(&id) {
            Some(Self::Ucun)
        } else {
            None
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "p25q80" => Some(Self::Puya),
            "uc25hq80" => Some(Self::Ucun),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Puya => "p25q80",
            Self::Ucun => "uc25hq80",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Test {
    digest: &'static str,
    chip: Chip,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Passed,
    Failed,
    Inconclusive,
}

pub struct Report {
    pub outcome: Outcome,
    pub details: String,
}

impl Test {
    pub fn for_package(raw: &[u8], chip: Chip) -> Option<Self> {
        let digest = match sha256_hex(raw).as_str() {
            CLIPPER_13 => CLIPPER_13,
            CLIPPER_131 => CLIPPER_131,
            _ => return None,
        };
        Some(Self { digest, chip })
    }

    pub fn run(self, firmware: &Path, emulator: &Path) -> Report {
        let output = Command::new("python3")
            .args(["-I", "-c", SCENARIO, "--fm1-live"]).arg(emulator)
            .args(["--chip", self.chip.name(), "--expected-sha256", self.digest])
            .arg("--").arg(firmware).output();
        match output {
            Ok(output) => {
                let outcome = match output.status.code() {
                    Some(0) => Outcome::Passed,
                    Some(1) if !output.stdout.is_empty() && output.stderr.is_empty() => Outcome::Failed,
                    _ => Outcome::Inconclusive,
                };
                let bytes = if outcome == Outcome::Inconclusive { &output.stderr } else { &output.stdout };
                let details = if bytes.is_empty() {
                    format!("Autosave runner exited with {}", output.status)
                } else {
                    String::from_utf8_lossy(bytes).trim().to_string()
                };
                Report { outcome, details }
            }
            Err(e) => Report {
                outcome: Outcome::Inconclusive,
                details: format!("Could not start Python 3 for the autosave check: {e}"),
            },
        }
    }
}
