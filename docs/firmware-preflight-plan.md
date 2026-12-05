# FM-1 firmware preflight and recovery plan

Inspect the contents of a selected `.fwsc` for evidence of support for the connected FM-1's flash chip. The desktop install preview and the read-only `inspect-firmware` command both use the same local Rust inspector. A static scan provides evidence for review. Runtime compatibility still requires device testing or a reviewed firmware implementation.

## Install flow

1. **Identify the unit.** After it enters ROM download mode, use the JEDEC ID already read by the loader. Display the connected chip (`0x856014` original Puya or `0xB36014` newer UCUN) in the install review. An unfamiliar ID stays unverified.
2. **Read the package.** Run the existing package, board, and decryption checks. Scan the decoded `app.bin` and, when present, `ota.bin` as packaged for the original and newer JEDEC IDs. Report each component separately.
3. **Offer a compatible build when available.** If the package supports only the older chip and the connected unit has the newer chip, offer the maker's compatible release or **Prepare compatible build** when a reviewed recipe covers that exact release. Return the resulting package to preflight for a fresh install preview.
4. **Review and confirm.** Show the scan beside the changed-sector preview. Flag an original-ID-only result on the newer chip. Ask for a separate acknowledgement and normal write confirmation. A changed selection or reconnect requires a fresh plan.
5. **Save the recovery backup.** Before erase, use the existing synced `.bin` and `.json` backup path. Reuse a file only if both files are present and the image still matches the verified pre-write state for this unit. A second install after a successful write therefore gets a new backup. Retain prior backups and show the selected backup filename. Abort the write if a backup cannot be saved and verified.
6. **Write and verify.** Keep the existing changed-sector writes and CRC/readback checks. After verification, ask the user to restart and test the firmware. Report successful byte verification separately from whether the firmware boots and retains a saved setting after power cycling.

The [inspection script](../scripts/inspect-firmware.sh) runs without a connected device or a compatibility catalog. The detector looks for complete 32-bit constants in either byte order. A match may occur in data or unused code, and an ID check may be assembled from several instructions or hidden inside an encoded component. Keep the result as **Chip support unverified** until there is stronger evidence. In the CLI, `--yes` still requires `--allow-unverified-chip` for an unverified install.

## Optional compatible build

Put this before confirmation, so the preview and backup are tied to the package the user will actually install. Start by offering a maker-provided compatible release of the same project. For example, Felucca documents newer-chip support starting with 1.8.2. Show the exact replacement version before the user selects it. [Felucca release guidance](https://github.com/hugelton/Felucca)

When the user needs the original release's behavior, add support one firmware family at a time:

1. **Prepare in a controlled build.** Pin the source revision and toolchain and apply a reviewed patch for that revision. Preserve support for the older chip while adding `0xB36014` in the app's flash handling and in its update or USB rescue loader where applicable. Build and package with the project's own tooling to produce a valid `.fwsc`. Clipper 1.3.1 is a concrete example of a fix covering all three paths. [Clipper release guidance](https://github.com/isod89/clipper-fm1)
2. **Offer only a tested result.** A recipe identifies the original `.fwsc` SHA-256, source revision, target chip, and SHA-256 of the tested output. Distribute the reviewed output or a version-specific delta derived from it where the project's license permits. This lets M-Flasher prepare the result without running a firmware project's build scripts on the user's Mac. A delta applies only to the exact input hash. Check the resulting hash and run the normal package, board, and decryption checks before offering installation.
3. **Install by explicit choice.** Keep the original `.fwsc` intact and show the modified package's version, provenance, and target chip in a fresh preview. Enable **Review and install** for a verified result, with the same backup and write confirmation as a normal package. If no reviewed recipe applies or any check fails, offer the maker's compatible release when available.

Avoid a generic chip-ID search and replace in compiled packages. The app, rescue mode, and update loader can have independent checks, and [`Package::parse`](../src/formats.rs) validates checksums in the package and flash image. The desktop install uses the flash payload and keeps the bootloader, so separately test that the installed firmware can update or enter recovery using its normal path. Qualify each recipe on both FM-1 chips for boot, project and preset persistence after power-off, a subsequent update, and restore from backup. [FirmwareHub notes for firmware authors](https://thefirmwarehub.com/submit/)

## Recovery flow

Offer **Restore pre-install backup** after a write failure and in the recent backups view after restart. Keep the reference across reconnects using the existing backup sidecar and unit ID when available. Reopen the unit in ROM download mode, freshly read the flash, and run the existing restore planner and checksum check. Show the chosen backup and require restore confirmation. When a backup's unit identity is uncertain, leave selection and confirmation with the user.

If the device cannot enter download mode through the running firmware, show the existing hardware and bootloader options appropriate to that unit. If the Mac cannot see the ROM device, explain why restore is unavailable and link the [FM-1 recovery guide](https://thefirmwarehub.com/tools/rescue/). Restoration starts only after the device is visible and the backup is validated.

## Implementation and verification

1. Keep the scan in [`src/firmware_compat.rs`](../src/firmware_compat.rs) and verify it against local packages with known behavior as fixtures become available.
2. Integrate it with `Session::plan_firmware` and write admission in [`src/ops.rs`](../src/ops.rs). Reuse the existing preview and confirmation in [`src/controller.rs`](../src/controller.rs) and [`src/ui.rs`](../src/ui.rs), and enforce the same decision in [`src/cli.rs`](../src/cli.rs). Keep the scope to FM-1 firmware installs in the native app. Bootloader installs are a separate flow.
3. Reuse backup and restore helpers. Track the backup for each pre-write image and make it easy to select in the existing restore view. Verify an exact same-unit restore with simulated flash before trying a hardware restore.
4. Test both byte orders, original-only and dual-chip references, missing or corrupt components, backup failure before erase, successive installs, and a changed selection or unit between review and confirmation. Use the existing [`FakeFlash` tests](../src/tests.rs) to verify that skipping acknowledgement leaves flash untouched.
5. Run `cargo test --release` and `cargo run --release` on Apple Silicon. On the connected FM-1, verify chip detection, the warning for an original-ID-only package, and backup creation. With an explicitly selected and confirmed compatible package, verify boot, save persistence across power cycling, and restore from the saved image.
6. Add the compatible-release option after the preflight works. Pilot a single version-specific build recipe and test wrong input and output hashes, unavailable recipes, and confirmation using the modified package. Enable that recipe after the hardware checks above pass.
