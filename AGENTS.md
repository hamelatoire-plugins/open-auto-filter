# Open Auto Filter

An auto filter plugin (VST3 and CLAP, plus an Audio Unit on macOS) in Rust, built with nice-plug and egui: a resonant filter whose cutoff is swept by a tempo-synced LFO and an envelope follower. `README.md` covers the features, how to build it and the release process. `docs/adr/` records why things are the way they are: read the ADR before changing what it covers. An ADR marked `proposed` isn't built on `main`.

## Commands

```sh
cargo test --lib                              # filter, LFO, envelope and engine tests
cargo xtask bundle auto_filter --release      # target/bundled/AutoFilter.vst3 and .clap
cargo run --release --bin auto-filter-standalone -- --input-device ""
```

Check changes to the editor in a host or the standalone, since the tests only cover the processing. Listen to changes to the filter or the modulation on real material too (drums, pads, a mix): the tests check responses, rates and stability, not how it sounds.

## Where things are

- `src/filter.rs`: the TPT state-variable filter, its modes and slopes, the resonance-to-Q curve, the cutoff clamp and the response the editor draws (ADR 0003).
- `src/lfo.rs`: the shapes, the synced note lengths, and the phase locked to the song position (ADR 0004).
- `src/envelope.rs`: the envelope follower (ADR 0005).
- `src/auto_filter.rs`: the engine: drive, modulation in octaves (ADR 0006), stereo phase, mix and output gain.
- `installer/`: the Windows wizard (`windows/`, ADR 0010), the macOS package (`macos/`, ADR 0014) and the Linux packages (`linux/build.sh`: .deb, .rpm and Arch, system-wide, ADR 0016).
- `src/update_check.rs`: the opt-in update notice (ADR 0017), copied from Open Bass Pedalboard. `src/host_tests.rs`: test-only host checks, the block size and the latency (ADR 0018). `src/accessibility.rs`: keyboard steps and the contrast and colour-vision arithmetic (ADR 0020). `au/build-auv3.sh`: the AUv3 (ADR 0019).
- `src/lib.rs`: parameters, the sidechain bus (ADR 0007), the host transport and what the editor reads. `src/editor.rs`: the window, with its simple and advanced views (ADR 0012). `src/presets.rs`: the factory presets the editor applies (ADR 0013). `src/user_presets.rs`: the user presets as JSON files (ADR 0015), copied unchanged from Open Lo-fi, where it's ADR 0016; a fix goes there and into every plugin. A new control goes in one view or the other; an advanced-only one also goes in `AutoFilterParams::hidden_changes`.

## Rules the code depends on

- **Real-time safe `process`:** allocate nothing in `process` and never lock on the audio thread. `assert_process_allocs` fails debug builds that allocate in `process`, and `processing_never_allocates` makes the same check in the tests; keep it passing.
- **The curve the editor draws is the one applied:** both use `filter::design`, and `drawn_response_matches_processed_audio` checks it.
- **Output never depends on the host's block size, and latency is never reported outside `activate()`** (ADR 0018): `src/host_tests.rs` checks both.
- **No NaNs or denormals out:** non-finite input is treated as silence, filter states are flushed, and the cutoff is clamped below Nyquist (`no_nans_from_bad_input_or_extreme_settings`, `stable_at_max_resonance_and_extreme_cutoffs`).
- **Saved identities are permanent:** hosts save the parameter `#[id]`s, the enum variant `#[id]`s, the `advanced_view` persist key (ADR 0012), `CLAP_ID`, `VST3_CLASS_ID`, the AU's manufacturer and subtype codes and the AUv3's subtype and bundle identifiers in `au/CMakeLists.txt` (ADR 0011, ADR 0019), the installer's `AppId` (ADR 0010), the macOS package identifiers (ADR 0014), the Linux package names (ADR 0016) and the `user-preset` persist key (ADR 0015). Renaming one breaks every saved session or install, so add new ones beside the old ones.
- **GPL-3.0-or-later:** the project's licence (ADR 0002). A new dependency needs a GPL-compatible licence.

## Pull requests

- `main` only accepts pull requests, and a ruleset requires the checks `Build windows`, `Build linux` and `Build macos-universal` by name. Renaming the build job in `.github/workflows/build.yml` means updating the ruleset. Auto-merge is on, so a pull request can be set to merge once those checks pass.
- A merged pull request publishes a release only when it has a `release:patch`, `release:minor` or `release:major` label (ADR 0009). Leave the label to the user unless they name one.
- Commit with the GitHub noreply address. The repository is public, so personal email addresses, local paths and credentials stay out of commits.
- Stage files by exact path.
- Show visible changes with screenshots in the pull request description. For changes with nothing visible, say so instead.
- After a release, `/update-website` brings `site/` up to date with it.
