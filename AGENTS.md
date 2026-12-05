# M-Flasher repository reference

M-Flasher is part of the wider M-VAVE project. It backs up and restores flash, installs `.fwsc` firmware, and replaces bootloaders on the FM-1, Fame MiniFM, and SMK-37 Pro / Elite. This reference was checked against `41a9767` (Cargo version `0.12.1`). Use the current source for behavior that has changed since that revision.

## Development workflow

- Work in small Agile increments. Agree on observable acceptance criteria for the current step, implement it, and verify the actual Mac GUI workflow with Lorenzo before starting the next phase. Use CLI and automated checks to support the GUI review. Record the observed results and any blockers in the [firmware preflight plan](docs/firmware-preflight-plan.md).
- When planning work, prioritize automation. Define observable pass/fail criteria and identify the existing test, script, or CI job that can exercise them. Record any checks that need physical hardware or human input.
- Add project source, test code, and documentation to Git. Put local app builds, downloaded emulator binaries, and firmware packages in a new dedicated folder under this M-Flasher project in Projects. Keep these local test files out of Git.
- When writing code, favor repeatable commands and deterministic fixtures. Reuse the existing harness and run the relevant checks before calling the work complete. If a check depends on unavailable hardware or tools, record what ran and what remains unverified.
- For firmware compatibility, prefer tests that execute the save and update paths and assert their results. Use source-level tests or emulated flash where practical, and keep physical-device verification explicit. Use literal-ID scans as supporting evidence.

## Firmware workflow priorities

- Keep M-Flasher as the unified Mac UI for firmware preflight, compatible release selection or repair, installation, and recovery. Automate package inspection, test execution, backup verification, and recovery preparation. Keep device writes and restores behind separate user confirmation.
- Determine chip support automatically from the exact firmware package where evidence permits. Exercise flash-handling behavior when possible and show when support remains inconclusive. Offer a maker-provided compatible release or a reviewed, tested repair when available. Require a fresh preflight for the selected output.
- Prioritize verified same-unit backup and recovery through ROM download mode. For preflight acceptance, run the emulator from the actual GUI and stop at the write confirmation.
- Lorenzo has the newer FM-1 flash variant (`0xB36014`, UC25HQ80). Use it for physical checks and use the emulator or fixtures for the original chip until original-chip hardware is available. Record which checks ran on hardware and which ran in simulation.

## Fork and primary platform

This checkout is Lorenzo Mondragon's open-source fork. `origin` is `Ldragon27/m-flasher`, and `upstream` is `jvitkauskas/m-flasher`. Lorenzo primarily uses the native app on an Apple Silicon Mac (`aarch64-apple-darwin`). Start local desktop verification on macOS and check the shared code paths when changes also affect other platforms.

- Build locally with `cargo build --release` and run `./target/release/m-flasher` for the window or `./target/release/m-flasher --help` for a CLI smoke test. Use `cargo test --release` for the native suite.
- USB download-mode operations exercise the libusb helper in [`src/macos.rs`](src/macos.rs), while the MIDI soft key uses `midir` through CoreMIDI. On a connected unit, run the GUI from the normal desktop session so the helper can prompt for elevation when needed.
- [`macos/package.sh`](macos/package.sh) makes the ad-hoc-signed `.app` and DMG from an existing binary. CI combines the Apple Silicon and Intel binaries before packaging a universal release.

## Desktop application

The native app is one Rust 2024 executable. [`src/main.rs`](src/main.rs) dispatches internal helper arguments first, starts the egui window with no arguments, and routes other arguments to the CLI. The window and CLI share the flash planning and execution code.

| Where | What to look for |
| --- | --- |
| [`src/cli.rs`](src/cli.rs) | Argument parsing, device and MIDI port selection, console confirmation, default backup location, `restart`, and `run-ram`. `run-ram` opens a ROM connection directly through `Connection::open`. Flash operations start a loader with `Connection::start` and open a `Session`. |
| [`src/ui.rs`](src/ui.rs), [`src/controller.rs`](src/controller.rs) | `App` renders a snapshot of `Shared`. `Controller` scans, connects, handles file selection, builds plans, and performs device work in background threads. `work_if` and `confirm` guard write admission against concurrent work, open file dialogs, and outdated choices. |
| [`src/ops.rs`](src/ops.rs) | `Session<F: Flash>` holds the verified flash image, device identity, and backup state. `plan_restore`, `plan_firmware`, and `plan_bootloader` build a `Plan`. `Session::apply` handles backup, erase, program, verification, and progress events. |
| [`src/formats.rs`](src/formats.rs) | Binary parsing and construction, CRC16 / CRC32, ENC, `.fwsc` packages, app and boot file tables, bootloader checksums, and boot configuration. |
| [`src/boards.rs`](src/boards.rs), [`src/sectormap.rs`](src/sectormap.rs) | `Analysis` identifies the board, firmware, and bootloader from flash evidence. `Board` defines compatible package names, bootloader tags, JEDEC hints, and per-unit regions. `sector_map` builds the GUI's 256-sector view. |
| [`src/jl.rs`](src/jl.rs) | `Connection<S: Scsi>` speaks the JieLi ROM and loader protocol and implements `Flash`. The ROM appears as a `WL82 UBOOT1.00` USB mass-storage device. A working loader can be reused. Loader startup tests access to flash and can retry in the alternate RAM slot. |
| [`src/midi.rs`](src/midi.rs) | Running-unit detection, user-selected output ports, and the SysEx soft key for switching to ROM download mode. The GUI remembers a manually chosen port for the process after the unit actually appears in download mode. Linux uses the ALSA sequencer interface with a raw-MIDI fallback. Windows and macOS use `midir`. |
| [`src/fonts.rs`](src/fonts.rs), [`src/wordmark.rs`](src/wordmark.rs), [`assets/`](assets/) | Embedded typography, system font fallback, wordmark rendering, and application artwork. |

### Native transport and privilege boundaries

| Platform | Device access |
| --- | --- |
| Linux | [`src/scsi.rs`](src/scsi.rs) uses `SG_IO` by default. `--features usb` selects libusb Bulk-Only Transport in [`src/usb.rs`](src/usb.rs). [`linux/70-m-flasher.rules`](linux/70-m-flasher.rules) provides device permissions. |
| macOS | [`src/macos.rs`](src/macos.rs) uses a root helper to claim the device from the disk driver and execute libusb transfers. |
| Windows | [`src/scsi.rs`](src/scsi.rs) uses `SCSI_PASS_THROUGH_DIRECT`. [`src/windows_helper.rs`](src/windows_helper.rs) handles UAC elevation and named-pipe IPC. [`build.rs`](build.rs) embeds the icon and an `AsInvoker` manifest. |

The normal GUI stays in the user session. The renderers are eframe with OpenGL on Linux and macOS, and wgpu with Direct3D 12 on Windows. See [`Cargo.toml`](Cargo.toml) and [`.cargo/config.toml`](.cargo/config.toml) for target-specific dependencies and link flags.

### Flash and write invariants

- The flash is 1 MiB (`0x100000`), with 4 KiB sectors and a 16 KiB boot area (`0x00000..0x04000`). Ranges in code are generally half-open. The final sector (`0xFF000..0x100000`) holds per-unit key/MAC data. The SMK-37 also has factory calibration at `0xC1000..0xC2000`.
- `Session::open` verifies the full read against the device CRC32 when available. A missing CRC32 triggers a second read and byte comparison. If the CRC32 disagrees, both reads must agree with each other and with the device CRC32.
- `Plan::new` accepts only changed sectors that fit wholly inside an allowed range. Desktop firmware installs write the package's app range and leave the boot area alone. Stock bootloader restoration uses the package's full boot area after validating its bootloader, configuration, and compatibility. For a bundled or custom `.boot`, use the existing boot-area builders to preserve the required configuration or chip-key record according to what the loader reads.
- Whole-flash restore uses the saved unit ID when both IDs are available, with factory data as the fallback evidence. It preserves factory regions for another unit and can preserve the boot area with `--keep-bootloader`. `check_backup_file` validates a SHA-256 when present and accepts a standalone `.bin` or an older sidecar without a hash.
- The desktop saves and syncs the `.bin` and `.json` before the first write in a session. `Session::apply` groups changed sectors into contiguous runs, verifies each run by CRC32 or readback, and retries a verification mismatch once. Keep planning and these checks in the shared session path for both native entry points.

## Browser application

[`web/index.html`](web/index.html), [`web/style.css`](web/style.css), and [`web/app.js`](web/app.js) form a static Web MIDI app with no build step. It needs SysEx access from HTTPS or localhost. It can read flash through m-bootloader's MIDI mode or a RAM stage delivered through running firmware's update route. ROM download mode uses the native app's USB disk transport.

| Where | What to look for |
| --- | --- |
| [`web/app.js`](web/app.js) | Session state, UI, stage startup, verified full reads, backup downloads, confirmations, package install, and reconnect. `applyPlan` starts a backup download before a planned write if needed. The standalone bootloader install and legacy package-only loader have distinct confirmation and backup behavior. |
| [`web/lib/formats.js`](web/lib/formats.js), [`web/lib/unit.js`](web/lib/unit.js) | Browser counterparts to the Rust format, board analysis, and planning code. Web flash plans exclude the boot area, final key sector, and board-specific protected regions. |
| [`web/lib/protocol.js`](web/lib/protocol.js) | SysEx framing and validation, port discovery, the command allowlist, and `Unit.serveUpdate`. Writes use the device's package update flow. Preserve the explicit command allowlist when changing this layer. |
| [`web/lib/assets.js`](web/lib/assets.js), [`web/assets/manifest.json`](web/assets/manifest.json) | Model-to-package mapping for the bootloader and the regular and listed stage variants. Native binaries are embedded from [`data/`](data/), with provenance in [`data/NOTICE.md`](data/NOTICE.md). The native loader, native bootloader, and browser packages have separate version tracking. |

When changing shared format semantics or board detection, check both Rust and JavaScript. Check each frontend's write constraints independently when changing a planner.

## Building and testing

```sh
cargo build --release
cargo test --release
# On Linux, to exercise the alternative transport build:
cargo test --release --features usb

node --test web/test/*.test.mjs
python3 -m http.server 8000 --directory web
```

- [`src/tests.rs`](src/tests.rs) has `FakeFlash` for NOR erase/program semantics and `MockRom` for loader startup, transport behavior, and RAM commands. Format and MIDI tests also live beside their Rust modules.
- [`web/test/formats.test.mjs`](web/test/formats.test.mjs) and [`web/test/protocol.test.mjs`](web/test/protocol.test.mjs) cover binary formats, planning, mocked MIDI, and the bundled assets. CI uses Node 22.
- Set `FLASHER_TEST_DATA` to a local fixture directory to exercise optional cases with real backups and vendor packages. The fixture names are in the test files. Missing fixtures cause early returns in Rust and explicit skips in the relevant browser tests. The basic suites use simulations and require no device.
- [`.github/workflows/build.yml`](.github/workflows/build.yml) builds Linux x86-64 and ARM64 archives and packages, a Windows ZIP, and a universal macOS DMG. Linux package install tests run in containers. Native releases publish from `v*` tags, and Windows signing depends on repository configuration. Package scripts live in [`linux/package/`](linux/package/) and [`macos/`](macos/).

For the user workflow and CLI options, see [`docs/usage.md`](docs/usage.md). For protocol background, fixture provenance, and reported hardware tests, see [`docs/development.md`](docs/development.md) and [`web/README.md`](web/README.md). The write guarantees and recovery limitations are in [`docs/safety.md`](docs/safety.md).
