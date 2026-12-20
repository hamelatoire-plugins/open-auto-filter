---
status: accepted (built)
---

# A macOS AUv3, wrapped by clap-wrapper like the AUv2

Some hosts load only AUv3 extensions, and an AUv3 runs out of process in its own sandbox, so a crash in the plugin doesn't take the host down. clap-wrapper v0.18.0, the tag ADR 0011 pins, has `target_add_auv3_wrapper` and `target_add_auv3_standalone_wrapper`, so the AUv3 is the same universal CLAP as the AUv2, wrapped a second time. This follows Open Bass Pedalboard's ADR 0073. No Rust changes.

## What is built

- `au/CMakeLists.txt` adds an appex target, `auto_filter_auv3`, and a host app, `auto_filter_auv3_app`, which carries the appex in `Contents/PlugIns`. They exist only when the file is configured with the Xcode generator, since clap-wrapper links an appex only with Xcode.
- `au/build-auv3.sh` configures with `-G Xcode` into `target/auv3` and writes `target/bundled/AutoFilter AUv3.app`. It needs Xcode itself, and targets macOS 12 (`AUV3_DEPLOYMENT_TARGET`). It copies the CLAP into the appex and signs from the inside out, so `codesign --deep` doesn't strip the appex's entitlements.
- `au/clap-wrapper-main-thread.patch`, applied to both Audio Units, makes clap-wrapper's thread check answer for AppKit's main thread only. Without it nice-plug believes XPC threads are the main thread and touches its editor from there, which aborts the extension (the pedalboard's `auval` failed with 4099).
- `au/auv3.entitlements`: the sandbox, which macOS requires to register an appex, and network client access for the update check (ADR 0017). The plugin opens no file dialogs, so it asks for no file access.
- CI builds the app on the macOS job, registers its extension with `pluginkit` and runs `auval -v aufx Afl3 Hmlt`.
- The macOS installer (ADR 0014) gets a fourth choice, **Audio Unit v3**, which installs the app to `/Applications`.

## Identity

New, permanent identifiers beside the AUv2's, which don't change:

- An effect (`aufx`) from `Hmlt` with subtype **`Afl3`**, not the AUv2's `Aflt`. With shared codes the system would choose between the two for every saved project; separate codes keep both installable and each project reopens the format it was saved with.
- Bundle identifiers: the app `com.hamelatoire.auto-filter-auv3`, the appex `com.hamelatoire.auto-filter-auv3.extension`.
- The installer's component package: `com.hamelatoire.open-auto-filter.auv3`.

Like ADR 0011's codes, hosts save these, so they never change.

## Consequences

- In the sandbox, the user presets and the update state live in the extension's container, apart from the other formats.
- Builds are ad-hoc signed. A user may need to open the app once from `/Applications` before hosts list the AUv3.
- A clap-wrapper bump now changes two wrappers and has to carry the patch; check `auval` for both.
- iOS and iPadOS are out of scope, as in the pedalboard: the App Store terms against the GPL need an answer first, and the egui editor has no UIKit host.
