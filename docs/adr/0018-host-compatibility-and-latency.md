---
status: accepted (built)
---

# Host compatibility: no latency, and the output doesn't depend on the block size

Open Bass Pedalboard found two host faults in 0.6 and 0.7 (its ADRs 0069 and 0078): its output depended on the host's block size, and a footswitch changed the latency it reported, which CLAP 1.2 allows only inside `activate()`. This checks both here and keeps them checked.

## Latency

The auto filter has no latency: the filter, the drive, the LFO and the envelope follower all work sample by sample, with no lookahead and no oversampling. It reports none, so no parameter can change it. `the_plugin_never_reports_a_latency` fails if `lib.rs` ever calls nice-plug's latency setter. If a future feature needs latency, report it from `activate()` only, never from a parameter: nice-plug at `93940e8` tells a CLAP host about a change at once, which clap-validator fails.

## Block size

`src/host_tests.rs` (test-only) drives the engine the way `process` does: per host block it applies the block settings and the transport (tempo, playing, song position), then processes every sample. It compares one long block with host blocks of 1, 7, 64, 100, 441, 480, 512, 1024 and 4096 frames, on a drum-like stereo loop through a band-pass with a synced sample & hold LFO, stereo phase, the envelope follower, drive and a partial mix:

- every block size matches within 1e-5 (the synced LFO re-reads the song position each block, so its phase can differ from the one it counted by a rounding error);
- each LFO shape at a free rate and two synced rates, mono, no host tempo, and 44.1 to 192 kHz all match too;
- the session state (the view, the user preset) survives a save and restore, and every parameter id is unique.

So the fix the pedalboard needed (pedalboard commit 0483263, an order change made at the end of a chunk) has no counterpart here: the engine has no chunks and no reorderable chain. The tests are there to keep it that way.

## Not done

- clap-validator and pluginval in CI, as the pedalboard's `validate` job runs them. A separate change.
- The hand-run matrix in the pedalboard's ADR 0069 (Logic, Reaper, Bitwig and others) has not been run for this plugin.
