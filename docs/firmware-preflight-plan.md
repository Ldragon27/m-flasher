# FM-1 firmware preflight and recovery plan

Inspect the contents of a selected `.fwsc` for evidence of support for the connected FM-1's flash chip. The desktop install preview and the read-only `inspect-firmware` command both use the same local Rust inspector. A static scan provides evidence for review. Runtime compatibility still requires device testing or a reviewed firmware implementation.

## Unified M-Flasher workflow

Keep the native M-Flasher UI and make its Rust workflow callable from the CLI for automation. Offer one screen for **Check firmware**, **Install**, and **Recover**, with a shared operation history. Start with the FM-1 on Apple Silicon. Keep USB writes inside the existing native transport and privileged helper. Run the emulator separately with virtual USB and fresh virtual flash. Connect it through a versioned result interface with a timeout and cancel support. Emulator output contributes evidence to the preview and has no path to the real flash writer.

| Evidence shown in the UI | How to obtain it | What to do with it |
| --- | --- | --- |
| Package and target validated | Parse the package, validate its model and integrity, and compare it with the chip and device identity observed in ROM mode. Inspect literal chip IDs as a diagnostic. | Block corrupt files and model mismatches. Keep an unknown chip result visible. |
| Boot and saving verified in emulation | Use a documented firmware-specific input sequence. Compare with an idle control and verify the same changed value after a fresh boot. | Record pass, fail, or inconclusive for the tested path. An unsupported control sequence is inconclusive. |
| Updater stages or completes | Record normal-updater package requests, staging, loader reconnect, completion, and the replacement boot independently. | Mark staging alone as partial evidence. The current emulator reset cannot validate the loader handoff. |
| Verified on hardware | Observe the normal updater completing and the intended firmware booting. Where two versions share a USB identity, use distinct version information or firmware readback. | Record the firmware SHA-256, chip and test method. Restrict the claim to the tested device and behavior. |

Store the evidence locally against exact package SHA-256, JEDEC ID, test scenario, and runner version. Invalidate automatic reuse when any changes. Hardware records also identify the unit and bootloader where available. Cache results for reproducibility and easy review. Treat timeouts, absent tooling, and unsupported scenarios as inconclusive.

### What one-click repair can cover

- If the same project publishes a compatible release, offer it first. Verify the artifact and rerun preflight after substitution.
- If keeping a particular release matters, use a reviewed source patch or a known-artifact delta generated from a tested build. Pin the input and output hashes and the build provenance. Test both chip variants for boot and persistence, then qualify updater and recovery behavior on hardware before treating the repair as fully verified. Preserve the original package. Keep builds isolated and respect each firmware's license.
- For an arbitrary unsupported binary, report the specific failed or unverified checks and offer a compatible release if found. A blanket ID rewrite could miss independent checks in the app, rescue code, or updater, and a chip-ID comparison alone says nothing about the code that follows it. [Clipper's compatibility fix](https://github.com/isod89/clipper-fm1#new-in-131-the-newer-flash-chip)

### Recoverable writes and interrupted sessions

Before the first erase, durably save and verify a full same-unit backup, and retain the last known working image alongside it. Record the selected artifact, device and chip, backup hash and path, planned regions, and verified write progress in a durable operation record. Keep ordinary installs scoped to the application region. Keep bootloader replacement under its own review and hardware qualification.

Upon reconnect, re-identify the unit and read back the affected sectors. Resume from observed flash contents and the approved target, using a fresh plan. Stop for review if the identity is ambiguous or the contents conflict with the operation. Verify the final bytes, then check for the intended firmware to boot. If it does not, offer the selected recovery target and explain how the app identified it. A timeout alone cannot establish a failed boot on every firmware.

| What the Mac sees | Recovery action |
| --- | --- |
| Running firmware with working USB MIDI | Try the documented switch to ROM download mode and wait for the unit to reconnect. |
| ROM download device | Automatically locate and verify a matching backup. Show the exact restore image and let the user approve the write. Without a backup, offer a reviewed reference recovery image matched to the model and chip, preserving unit-specific areas where the format allows. A reference image cannot recover missing user data. |
| No device in any supported mode | Guide the user through the model's documented recovery controls and, if needed, the external recovery fixture. Resume when the ROM or fixture is detected. Software requires a communicating interface and functioning flash hardware. [Firmware Hub rescue guide](https://thefirmwarehub.com/tools/rescue/) |

### Delivery order

1. **Recover first.** Build the same-unit backup and restore workflow with durable interrupted-operation detection. Use `FakeFlash` to test a missing or corrupt backup, wrong-device reconnect, disconnect during erase or write, and restoration from a partially written image. Compare the restored image to the saved bytes. Run a verified restore on a backed-up unit before relying on it for experiments.
2. **Add one-click preflight.** Connect the existing scanner and Clipper autosave regression to the preview. Keep the Clipper 1.3 failure and 1.3.1 success as regression cases for UC25HQ80, and an emulator timeout as an inconclusive case. Build out additional scenarios only as their checks become repeatable.
3. **Add compatible replacement and one repair recipe.** Start with an explicitly selected, source-available firmware family. Expand coverage only as verified checks and recovery evidence accumulate. Keep device writes and restores behind approval while automating package checks, backup selection, target verification, progress tracking, and recovery preparation.

## Install flow

1. **Identify the unit.** After it enters ROM download mode, use the JEDEC ID already read by the loader. Display the connected chip (`0x856014` original Puya or `0xB36014` newer UCUN) in the install review. An unfamiliar ID stays unverified.
2. **Read the package.** Run the existing package, board, and decryption checks. Scan the decoded `app.bin` and, when present, `ota.bin` as packaged for the original and newer JEDEC IDs. Report each component separately.
3. **Offer a compatible build when available.** If the package supports only the older chip and the connected unit has the newer chip, offer the maker's compatible release or **Prepare compatible build** when a reviewed recipe covers that exact release. Return the resulting package to preflight for a fresh install preview.
4. **Review and confirm.** Show the scan beside the changed-sector preview. Flag an original-ID-only result on the newer chip. Ask for a separate acknowledgement and normal write confirmation. A changed selection or reconnect requires a fresh plan.
5. **Save the recovery backup.** Before erase, use the existing synced `.bin` and `.json` backup path. Reuse a file only if both files are present and the image still matches the verified pre-write state for this unit. A second install after a successful write therefore gets a new backup. Retain prior backups and show the selected backup filename. Abort the write if a backup cannot be saved and verified.
6. **Write and verify.** Keep the existing changed-sector writes and CRC/readback checks. After verification, ask the user to restart and test the firmware. Report successful byte verification separately from whether the firmware boots and retains a saved setting after power cycling.

The [inspection script](../scripts/inspect-firmware.sh) runs without a connected device or a compatibility catalog. The detector looks for complete 32-bit constants in either byte order. A match may occur in data or unused code, and an ID check may be assembled from several instructions or hidden inside an encoded component. Keep the result as **Chip support unverified** until there is stronger evidence. In the CLI, `--yes` still requires `--allow-unverified-chip` for an unverified install.

## Optional compatible build

The native app offers the maker's Clipper 1.3.1 release when the reviewed
package matches the Clipper 1.3 SHA-256 and the connected chip is UC25HQ80.
It searches the selected package's folder, then tries the pinned local
delta before downloading the GitHub release asset over HTTPS. M-Flasher checks the tested 1.3.1 SHA-256
before saving a download. It preserves existing files and shows a local file
picker after a download or save failure. The new review starts with a fresh
acknowledgement and emulator status. Source patching is future work.

Mac GUI acceptance on December 5, 2026 used a connected UC25HQ80 FM-1.
**Use 1.3.1** located the package next to 1.3 and opened a fresh review
automatically. A fresh autosave test passed from that review, and the
acceptance run ended before writing. The fixture test rejected a modified copy and
confirmed that the original Puya chip receives no replacement offer.

A separate Mac GUI run started with only 1.3 in the test folder.
**Use 1.3.1** downloaded the official asset and opened a fresh review.
Both files' SHA-256 values matched the expected releases, and autosave
passed on the downloaded package. The run ended before writing to flash.

The offline recipe in [`scripts/make-clipper-delta.py`](../scripts/make-clipper-delta.py)
reconstructs the official `v1.3.1` release, which the maker traces to commit
`7bc15a9`. It publishes no new firmware build. The original package, delta,
and output each have an exact pinned SHA-256. Generate the delta locally
from the two official packages and keep it in the local project test
folder. The fixture test covers wrong input, a modified delta, and
byte-for-byte equality with the official output.

Mac GUI acceptance started with only Clipper 1.3 and the local delta in
the test folder. **Use 1.3.1** prepared the byte-identical release, opened
a fresh review, and left the original package intact. Autosave passed in
the emulator for the connected FM-1's chip. The run ended before writing.

Put this before confirmation, so the preview and backup are tied to the package the user will actually install. Start by offering a maker-provided compatible release of the same project. For example, Felucca documents newer-chip support starting with 1.8.2. Show the exact replacement version before the user selects it. [Felucca release guidance](https://github.com/hugelton/Felucca)

When the user needs the original release's behavior, add support one firmware family at a time:

1. **Prepare in a controlled build.** Pin the source revision and toolchain and apply a reviewed patch for that revision. Preserve support for the older chip while adding `0xB36014` in the app's flash handling and in its update or USB rescue loader where applicable. Build and package with the project's own tooling to produce a valid `.fwsc`. Clipper 1.3.1 is a concrete example of a fix covering all three paths. [Clipper release guidance](https://github.com/isod89/clipper-fm1)
2. **Offer only a tested result.** A recipe identifies the original `.fwsc` SHA-256, source revision, target chip, and SHA-256 of the tested output. Distribute the reviewed output or a version-specific delta derived from it where the project's license permits. This lets M-Flasher prepare the result without running a firmware project's build scripts on the user's Mac. A delta applies only to the exact input hash. Check the resulting hash and run the normal package, board, and decryption checks before offering installation.
3. **Install by explicit choice.** Keep the original `.fwsc` intact and show the modified package's version, provenance, and target chip in a fresh preview. Enable **Review and install** for a verified result, with the same backup and write confirmation as a normal package. If no reviewed recipe applies or any check fails, offer the maker's compatible release when available.

Avoid a generic chip-ID search and replace in compiled packages. The app, rescue mode, and update loader can have independent checks, and [`Package::parse`](../src/formats.rs) validates checksums in the package and flash image. The desktop install uses the flash payload and keeps the bootloader, so separately test that the installed firmware can update or enter recovery using its normal path. Qualify each recipe on both FM-1 chips for boot, project and preset persistence after power-off, a subsequent update, and restore from backup. [FirmwareHub notes for firmware authors](https://thefirmwarehub.com/submit/)

## Recovery flow

The December 5, 2026 Mac GUI backup-only acceptance run saved a full
1,048,576-byte image from a newer-chip FM-1 running stock 015. The backup
sidecar recorded a flash UID and the `0xB36014` JEDEC ID. An independent
SHA-256 calculation matched the sidecar. The GUI accepted the backup in
the same session and reported zero sectors to write. The run stopped at
that preview.

With Lorenzo's approval, the Mac GUI then installed the verified Clipper
1.3.1 package on that unit. It recorded the pre-install backup and verified
all 143 application sectors at `0x04000..0x93000` (exclusive upper bound)
after writing. The bootloader region was outside the write plan.
Lorenzo confirmed that Clipper booted and that a working-patch edit
persisted across a physical power cycle.

With Clipper running, **Choose its MIDI port** → **Clipper** → **Send Message**
switched the FM-1 into download mode. The first macOS USB connection failed
while the device was switching modes. Reopening M-Flasher with the FM-1 still
powered and connected established a fresh session. The GUI saved a full backup
of the Clipper state, restored stock FM-1 015 from the pre-install backup, and
read back and verified all 145 changed sectors (`0x04000–0x92FFF`,
`0x9F000–0x9FFFF`, and `0xFE000–0xFEFFF`). A later macOS USB check saw the
device enumerate as `FM-1` in normal mode. A fresh full-flash comparison
against the original backup and a hands-on stock control check were not
recorded.

Offer **Restore pre-install backup** after a write failure and in the recent backups view after restart. Keep the reference across reconnects using the existing backup sidecar and unit ID when available. Reopen the unit in ROM download mode, freshly read the flash, and run the existing restore planner and checksum check. Show the chosen backup and require restore confirmation. When a backup's unit identity is uncertain, leave selection and confirmation with the user.

If the device cannot enter download mode through the running firmware, show the existing hardware and bootloader options appropriate to that unit. If the Mac cannot see the ROM device, explain why restore is unavailable and link the [FM-1 recovery guide](https://thefirmwarehub.com/tools/rescue/). Restoration starts only after the device is visible and the backup is validated.

## Implementation and verification

### Native interrupted-install recovery

Before the first FM-1 firmware erase, the native app records the flash UID,
JEDEC ID, verified backup filename and SHA-256, target image SHA-256, and
planned sectors in the active backup folder. Reconnecting in ROM download
mode selects recovery only for a matching partial install with a verified
backup. The restore requires approval and only touches sectors the install
could have changed. The same checks run with `m-flasher recover`. A fresh
flash read distinguishes an interrupted write from an original or fully
written image.

The simulated NOR tests cover USB loss after erase, a second interruption
during restore, missing or changed backups, the wrong unit or chip, and
changes outside the recorded sectors. The restore test compares all flash
bytes with the pre-install backup. Interrupted-install recovery has been
exercised in the simulator. The physical test above exercised the standard
full-backup restore after a completed installation.

### Emulated Clipper regression

The native **Test Autosave** action in firmware review uses the connected
unit's JEDEC ID and only runs for the two Clipper release hashes. The CLI
exposes the same check with `test-firmware`. The runner requires fm1-live
0.5.1, verifies the package hash again, and emulates an isolated copy. The
review retains the result for that plan revision and still requires chip
acknowledgement. A persistent evidence cache and scenarios for additional
firmware are future work.

Run [`scripts/test-clipper-autosave.py`](../scripts/test-clipper-autosave.py) with the Apple Silicon `fm1-live` binary from [fm1-emu 0.5.1](https://github.com/joakimeriksson/fm1-emu/releases/tag/v0.5.1) and a [Clipper release package](https://github.com/isod89/clipper-fm1/releases):

```sh
python3 scripts/test-clipper-autosave.py --fm1-live /path/to/fm1-live /path/to/clipper-1.3.1.fwsc
```

The test uses a fresh virtual flash for each idle control and edited run. It changes two patch controls, allows 24.4 emulated seconds for autosave, and reboots with that flash. It checks that the edit changed the expected autosave sector relative to the idle control and that the displayed values reappear after reboot. The idle control matters because Clipper can write an autosave even with no input. The JSON report covers both chip variants by default, with `--chip uc25hq80` for the newer chip alone.

| Clipper | Original Puya | Newer UCUN |
| --- | --- | --- |
| 1.3 | Change restored | Change lost |
| 1.3.1 | Change restored | Change restored |

This is a regression test for those Clipper releases and their screen layout. It exercises the emulated autosave path. The updater and physical-device behavior require their own verification. The generic [fm1-chiptest](https://github.com/kidbee85-beep/fm1-chiptest) can check packages whose Save button commits directly, but its exit code alone is insufficient for a firmware that opens a menu on Save.

On December 5, 2026, the Mac GUI detected the connected FM-1's newer
`0xB36014` flash and selected UC25HQ80 for the autosave test. The review
reported a failure for Clipper 1.3 and a pass for 1.3.1. Selecting the second
package reset the first result. After the pass, the GUI showed a separate
write confirmation. The acceptance test stopped before any flash write.

### FM-1+VA Version 102 preset persistence

The December 5, 2026 offline run inspected the supplied `FM-1+VA-102.fwsc`
(`FM-1_102`, SHA-256
`7b169a69b30570581d0ebc7b44851e3e08898d2956ade155363bcf18fac5c348`). The
scanner found neither supported chip ID as a full 32-bit constant in
`app.bin` or the packaged `ota.bin`. The built-in Clipper scenario does
not cover this package.

In fm1-live 0.5.1, the firmware booted on both P25Q80 and UC25HQ80. Each
test started from a copy of that chip model's initialized emulated flash.
On preset 001, the scripted input `2500:e1:+7,3100:SAVE,3400:SAVE^`
changed Release from 23 to 25. After a fresh emulator launch with the
saved flash, the screen still showed 25. The edit-only control reverted
to 23 and left the flash unchanged. The saved image differed from the
idle control in sectors `0xEE000` and `0xFA000` on both chip models. This
run verified preset persistence in emulation.

The same unmodified package was then installed through the Mac GUI on the
physical `0xB36014` FM-1 running stock 015. M-Flasher saved a full stock
backup before writing, read back and verified all 182 changed sectors
(`0x04000–0xB9FFF`), and identified the result as `FM-1 102 (Baud Girl)`.
The backup's SHA-256 matched its sidecar. Normal boot, preset persistence
on physical hardware, and the firmware's normal updater were pending at
write verification.

### Emulated updater staging

On `fm1-live` 0.5.1 with the UC25HQ80 selected, Clipper 1.3 boots and identifies itself but sends no package requests after the upgrade command. Clipper 1.3.1 and Felucca 1.8.2 each requested 18 package chunks and reached the staging success exchange when served a verified release of the other firmware. After the watchdog reset, the emulator enumerated the original app again instead of the updater. Treat those runs as **staging verified, installer handoff unverified**. The emulator's reset path restores the original CPU boot state. [Emulator reset code](https://github.com/joakimeriksson/fm1-emu/blob/v0.5.1/crates/fm1-soc/src/lib.rs)

The stock headless emulator can repeat the first-request check. It sends the identity query and then the updater command over virtual USB. On a compatible package, look for a request for the first 512 bytes after the upgrade command. This probe does not serve any package bytes.

```sh
FM1_BENCH_KEYS='' FM1_USB_SEND='1400:F0003245000000407FF7;2500:F02224357FF7' \
  /path/to/fm1-live --fwsc /path/to/firmware.fwsc --flash-chip uc25hq80 --usb --shot 6200
```

### Remaining work

The Firmware Hub lists [a second, QEMU-based FM-1 emulator](https://thefirmwarehub.com/tools/#emulators). Its [architecture documentation](https://github.com/simonjohansson/fm1-emulator/blob/main/docs/architecture.md) excludes ROM/SPL execution and lists USB MIDI as incomplete or unverified. The checkout reviewed on December 5, 2026 returns the original Puya JEDEC ID from its NOR model. It cannot establish the newer-chip updater handoff in its current form. For a physical validation run, use M-Flasher to make the full backup in download mode, then exercise the firmware's normal updater and verify that the replacement boots. Keep the [Firmware Hub's Mac recovery instructions](https://thefirmwarehub.com/tools/rescue/) available for that test.

1. Keep the scan in [`src/firmware_compat.rs`](../src/firmware_compat.rs) and verify it against local packages with known behavior as fixtures become available.
2. Integrate it with `Session::plan_firmware` and write admission in [`src/ops.rs`](../src/ops.rs). Reuse the existing preview and confirmation in [`src/controller.rs`](../src/controller.rs) and [`src/ui.rs`](../src/ui.rs), and enforce the same decision in [`src/cli.rs`](../src/cli.rs). Keep the scope to FM-1 firmware installs in the native app. Bootloader installs are a separate flow.
3. Reuse backup and restore helpers. Track the backup for each pre-write image and make it easy to select in the existing restore view. Verify an exact same-unit restore with simulated flash before trying a hardware restore.
4. Test both byte orders, original-only and dual-chip references, missing or corrupt components, backup failure before erase, successive installs, and a changed selection or unit between review and confirmation. Use the existing [`FakeFlash` tests](../src/tests.rs) to verify that skipping acknowledgement leaves flash untouched.
5. Run `cargo test --release` and `cargo run --release` on Apple Silicon. On the connected FM-1, verify chip detection, the warning for an original-ID-only package, and backup creation. With an explicitly selected and confirmed compatible package, verify boot, save persistence across power cycling, and restore from the saved image.
6. Add the compatible-release option after the preflight works. Pilot a single version-specific build recipe and test wrong input and output hashes, unavailable recipes, and confirmation using the modified package. Enable that recipe after the hardware checks above pass.
