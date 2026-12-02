---
status: accepted (built)
---

# User presets are JSON files in a per-user folder

Users can save the current settings as a preset of their own, load it later from the same menu as the factory presets ([ADR 0013](0013-factory-presets-in-the-editor.md)), and delete it. Each preset is a `<name>.json` file in `Documents\Hamelatoire\Open Auto Filter\Presets` on Windows, `~/Documents/Hamelatoire/Open Auto Filter/Presets` on Linux, or `~/Library/Audio/Presets/Hamelatoire/Open Auto Filter/Presets` on macOS. The Folder button opens it.

The design, the file format and the compatibility rules are the same as in Open Lo-fi's ADR 0016 (`docs/adr/0016-user-presets.md` in that repository), and the code is its `src/user_presets.rs`, copied unchanged (the plugins share no crate). This plugin passes in its name, its CLAP ID (`com.hamelatoire.auto-filter`, so a file from another plugin is skipped), the parameters a preset leaves alone (`presets::KEPT`: mix, output and the sidechain switch) and its factory presets.

## Here

- The menu lists the factory presets, then the user presets, and shows the selected user preset's name while every parameter matches it.
- The selected preset's name is a `#[persist = "user-preset"]` field, so it survives closing the editor and reloading the project. The audio thread never reads it.
- Loading goes through the host one parameter at a time, like a factory preset, so it's undoable and automatable.
- Every parameter is saved by its `#[id]` as a plain value, so a file stays meaningful if a range changes, and a file with a missing or unknown parameter still loads.

## Considered Options

The options are the same as Open Lo-fi's ADR 0016: the host's own preset system (different per host and format), normalized values (a range change would silently change every saved preset), one file for every preset, a shared crate, and a hidden config folder.

## Consequences

- The `user-preset` persist key is permanent: renaming it loses the remembered name in every saved project.
- Changing `Plugin::NAME` moves the presets folder; don't, or move the files.
- A fix to `src/user_presets.rs` has to be copied to every plugin, Open Lo-fi included.
