#!/usr/bin/env python3
"""Check Clipper's working-patch autosave using fm1-live 0.5.1."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile


CHIPS = ("p25q80", "uc25hq80")
# Clipper waits at least 20 seconds between autosaves, including after boot.
RUNTIME_MS = 24_400
PATCH_CHANGE = "2400:e0:+7,2500:e1:+9"
AUTOSAVE_SECTOR = 0x9F000
SECTOR_SIZE = 4096


def displayed_values(panel):
    magic, size, depth, pixels = panel.read_bytes().split(b"\n", 3)
    if (magic, size, depth) != (b"P6", b"1280 820", b"255") or len(pixels) != 1280 * 820 * 3:
        raise ValueError("expected the 1280x820 FM-1 panel from fm1-live 0.5.1")
    # Two parameter readouts on Clipper's HOME page. Exclude the animated scope.
    return b"".join(pixels[(y * 1280 + 378) * 3:(y * 1280 + 604) * 3] for y in range(127, 164))


def boot(emulator, firmware, chip, flash, panel, inputs):
    env = {key: value for key, value in os.environ.items() if not key.startswith("FM1_")}
    env.update(FM1_BENCH_KEYS=inputs, FM1_BENCH_PANEL=str(panel))
    result = subprocess.run(
        [str(emulator), "--fwsc", str(firmware), "--flash-chip", chip,
         "--bench", str(RUNTIME_MS), "--flash", str(flash)],
        cwd=flash.parent, env=env, capture_output=True, text=True, timeout=60,
    )
    writes = re.search(r"flash: (\d+) erases / programs", result.stdout)
    if result.returncode or not writes or not re.search(r"\b\d+ ms emulated at", result.stdout):
        raise RuntimeError(f"{chip}: fm1-live did not finish the run: {result.stderr[-1000:]}")
    image = flash.read_bytes()
    if len(image) != 1024 * 1024:
        raise ValueError(f"{chip}: expected a 1 MiB flash image")
    return int(writes[1]), image, displayed_values(panel)


def run_chip(emulator, firmware, directory, chip):
    directory.mkdir()
    baseline_flash = directory / "baseline.bin"
    edited_flash = directory / "edited.bin"
    baseline = boot(emulator, firmware, chip, baseline_flash, directory / "baseline.ppm", "")
    edited = boot(emulator, firmware, chip, edited_flash, directory / "edited.ppm", PATCH_CHANGE)
    rebooted = boot(emulator, firmware, chip, edited_flash, directory / "rebooted.ppm", "")
    sector = slice(AUTOSAVE_SECTOR, AUTOSAVE_SECTOR + SECTOR_SIZE)
    checks = {
        "input_changed_display": edited[2] != baseline[2],
        "autosave_differs_from_idle_boot": edited[1][sector] != baseline[1][sector],
        "reboot_restored_display": rebooted[2] == edited[2] and rebooted[2] != baseline[2],
        "reboot_kept_saved_flash_without_writes": rebooted[1] == edited[1] and rebooted[0] == 0,
    }
    return {"chip": chip, "pass": all(checks.values()), "checks": checks,
            "flash_operations": {"idle": baseline[0], "edited": edited[0], "reboot": rebooted[0]}}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--fm1-live", type=Path, required=True)
    parser.add_argument("--chip", choices=CHIPS, action="append", help="repeat for both chips, or omit to test both")
    parser.add_argument("--expected-sha256", help="require this exact input package")
    parser.add_argument("firmware", type=Path)
    args = parser.parse_args()
    firmware, emulator = args.firmware.resolve(), args.fm1_live.resolve()
    chips = list(dict.fromkeys(args.chip or CHIPS))
    try:
        raw = firmware.read_bytes()
        digest = hashlib.sha256(raw).hexdigest()
        if args.expected_sha256 and digest != args.expected_sha256:
            raise ValueError("the package changed after review. Choose it again to make a fresh plan")
        version = subprocess.run([str(emulator), "--version"], check=True, capture_output=True, text=True, timeout=5)
        if version.stdout.split()[:2] != ["fm1-live", "0.5.1"]:
            raise ValueError("this scenario requires fm1-live 0.5.1")
        with tempfile.TemporaryDirectory(prefix="clipper-autosave-") as scratch:
            snapshot = Path(scratch) / "firmware.fwsc"
            snapshot.write_bytes(raw)
            with ThreadPoolExecutor(max_workers=len(chips)) as pool:
                jobs = [pool.submit(run_chip, emulator, snapshot, Path(scratch) / chip, chip) for chip in chips]
                results = [job.result() for job in jobs]
        if any(not result["checks"]["input_changed_display"] for result in results):
            raise ValueError("the emulated controls did not produce the expected panel edit")
    except (OSError, RuntimeError, ValueError, subprocess.SubprocessError) as error:
        parser.exit(2, f"Inconclusive: {error}\n")
    print(json.dumps({"firmware": firmware.name, "sha256": digest, "results": results}, indent=2))
    return 0 if all(result["pass"] for result in results) else 1


if __name__ == "__main__":
    raise SystemExit(main())
