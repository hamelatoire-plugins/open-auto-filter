//! Host compatibility checks (ADR 0018). Test-only: nothing here is built into the plugin.
//!
//! Each run copies the way `OpenAutoFilter::process` drives the engine: per host block, the
//! block settings and the host's transport (tempo, playing, song position) are applied, then
//! every sample is processed with its smoothed settings. Hosts cut the same audio into blocks
//! of any size, and offline bounces use other sizes than real-time playback, so the output
//! must not depend on where the blocks fall.

use crate::auto_filter::{AutoFilter, BlockSettings, SampleSettings, MAX_CHANNELS};
use crate::filter::{Mode, Slope};
use crate::lfo::{Division, Rate, Shape, Transport};

const SR: f32 = 48_000.0;
const TEMPO: f64 = 120.0;

/// Largest sample difference a host block size may cause. The synced LFO re-reads the song
/// position each block, so its phase can differ from the one it counted by a rounding error;
/// this absorbs that, far below anything audible.
const TOLERANCE: f32 = 1e-5;

type Frame = [f32; MAX_CHANNELS];

/// Two seconds of a drum-like loop: a decaying low thump and a noise burst on every beat, with
/// the right channel a little different so the stereo paths are not identical.
fn drum_input(frames: usize, sr: f32) -> Vec<Frame> {
    use std::f32::consts::TAU;
    let beat = (sr * 60.0 / TEMPO as f32) as usize;
    let mut seed = 7u32;
    (0..frames)
        .map(|n| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = (seed >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0;
            let t = (n % beat) as f32 / sr;
            let thump = (-t / 0.12).exp() * (TAU * 60.0 * t).sin();
            let hat = (-t / 0.03).exp() * noise;
            [0.5 * thump + 0.3 * hat, 0.45 * thump + 0.35 * hat]
        })
        .collect()
}

/// Everything the host-facing paths touch: a synced sample & hold LFO with stereo phase, the
/// envelope follower, resonance, drive and a partial mix.
fn busy() -> (BlockSettings, SampleSettings) {
    let block = BlockSettings {
        mode: Mode::BandPass,
        slope: Slope::Db24,
        shape: Shape::SampleAndHold,
        rate: Rate::Sync(Division::EighthTriplet),
        phase_offset: 0.1,
        stereo_phase: 0.25,
        retrigger: true,
        attack_ms: 5.0,
        release_ms: 120.0,
    };
    let sample = SampleSettings {
        cutoff_hz: 700.0,
        resonance: 0.7,
        drive_db: 6.0,
        lfo_depth: 2.0,
        env_amount: 1.5,
        mix: 0.8,
        output_gain: 0.9,
    };
    (block, sample)
}

/// Runs `input` the way the plugin does: `host_block` frames per host call, each call applying
/// the block settings and the transport at the block's first frame.
fn run_as_host(input: &[Frame], channels: usize, host_block: usize, sr: f32, tempo: Option<f64>, block: &BlockSettings, s: &SampleSettings) -> Vec<Frame> {
    let mut engine = AutoFilter::new(sr);
    let mut out = input.to_vec();
    for (b, frames) in out.chunks_mut(host_block).enumerate() {
        let start = b * host_block;
        let beats = tempo.map(|t| start as f64 / sr as f64 * t / 60.0);
        engine.set_block(block, &Transport { playing: true, tempo, pos_beats: beats });
        for frame in frames {
            let x = *frame;
            engine.process(s, &x[..channels], &x[..channels], &mut frame[..channels]);
        }
    }
    out
}

/// The largest sample difference between two runs, over every channel.
fn max_diff(a: &[Frame], b: &[Frame]) -> f32 {
    a.iter().zip(b).flat_map(|(x, y)| (0..MAX_CHANNELS).map(move |c| (x[c] - y[c]).abs())).fold(0.0, f32::max)
}

#[test]
fn block_size_does_not_change_the_output() {
    let input = drum_input(2 * SR as usize, SR);
    let (block, s) = busy();
    let reference = run_as_host(&input, 2, input.len(), SR, Some(TEMPO), &block, &s);
    for host_block in [1usize, 7, 64, 100, 441, 480, 512, 1024, 4096] {
        let out = run_as_host(&input, 2, host_block, SR, Some(TEMPO), &block, &s);
        let d = max_diff(&reference, &out);
        assert!(d < TOLERANCE, "host block {host_block}: max |diff| {d:e}");
    }
}

/// Each LFO shape and rate kind on its own, so a dependence can be pinned on the one that causes it.
#[test]
fn block_size_does_not_change_any_shape_or_rate() {
    let input = drum_input(SR as usize, SR);
    let (base, s) = busy();
    for shape in [Shape::Sine, Shape::Triangle, Shape::SawUp, Shape::SawDown, Shape::Square, Shape::SampleAndHold] {
        for rate in [Rate::Hz(3.3), Rate::Sync(Division::Quarter), Rate::Sync(Division::SixteenthDotted)] {
            let block = BlockSettings { shape, rate, ..base };
            let reference = run_as_host(&input, 2, input.len(), SR, Some(TEMPO), &block, &s);
            for host_block in [1usize, 7, 480, 512] {
                let out = run_as_host(&input, 2, host_block, SR, Some(TEMPO), &block, &s);
                let d = max_diff(&reference, &out);
                assert!(d < TOLERANCE, "{shape:?} {rate:?}, host block {host_block}: max |diff| {d:e}");
            }
        }
    }
}

/// Mono (the plugin's second layout) gives the same answer at any block size.
#[test]
fn block_size_does_not_change_the_mono_output() {
    let input: Vec<Frame> = drum_input(SR as usize, SR).into_iter().map(|f| [f[0], 0.0]).collect();
    let (block, s) = busy();
    let reference = run_as_host(&input, 1, input.len(), SR, Some(TEMPO), &block, &s);
    for host_block in [1usize, 64, 441, 512] {
        let out = run_as_host(&input, 1, host_block, SR, Some(TEMPO), &block, &s);
        let d = max_diff(&reference, &out);
        assert!(d < TOLERANCE, "mono host block {host_block}: max |diff| {d:e}");
    }
}

/// Some offline renders and stopped transports give no tempo or position. The synced LFO falls
/// back to 120 BPM and counts its own phase, so the output is finite, audible and still the same
/// at any block size.
#[test]
fn a_host_without_tempo_still_gives_the_same_finite_signal() {
    let input = drum_input(SR as usize, SR);
    let (block, s) = busy();
    let reference = run_as_host(&input, 2, input.len(), SR, None, &block, &s);
    assert!(reference.iter().all(|f| f.iter().all(|x| x.is_finite())));
    assert!(reference.iter().flatten().any(|x| x.abs() > 0.01));
    for host_block in [1usize, 441, 512] {
        let d = max_diff(&reference, &run_as_host(&input, 2, host_block, SR, None, &block, &s));
        assert!(d < TOLERANCE, "no tempo, host block {host_block}: max |diff| {d:e}");
    }
}

/// Hosts run at 44.1, 48, 88.2, 96 and 192 kHz. Each rate must stay finite and audible, and the
/// block size must not matter at any of them.
#[test]
fn every_common_sample_rate_is_finite_and_block_size_independent() {
    let (block, s) = busy();
    for sr in [44_100.0f32, 48_000.0, 88_200.0, 96_000.0, 192_000.0] {
        let input = drum_input(sr as usize / 2, sr);
        let reference = run_as_host(&input, 2, input.len(), sr, Some(TEMPO), &block, &s);
        let finite = reference.iter().all(|f| f.iter().all(|x| x.is_finite()));
        let rms = (reference.iter().map(|f| f[0] * f[0]).sum::<f32>() / reference.len() as f32).sqrt();
        assert!(finite && rms > 0.0, "{sr} Hz: finite {finite}, rms {rms}");
        let d = max_diff(&reference, &run_as_host(&input, 2, 480, sr, Some(TEMPO), &block, &s));
        assert!(d < TOLERANCE, "{sr} Hz, host block 480: max |diff| {d:e}");
    }
}

/// The plugin has no latency, so it reports none and nothing can change it (ADR 0018). CLAP 1.2
/// allows a latency change only inside `activate()`, and nice-plug reports one from anywhere, so
/// a call outside `activate()` would fail clap-validator. If latency is ever added, report it
/// from `activate()` only and never from a parameter.
#[test]
fn the_plugin_never_reports_a_latency() {
    let source = include_str!("lib.rs");
    let call = ["set_latency", "_samples("].concat();
    assert!(!source.contains(&call), "lib.rs reports a latency: see ADR 0018");
}

/// The host saves the parameters and the persisted fields as a session, and restores them into a
/// fresh instance. Every field must come back as it was saved.
#[test]
fn the_session_state_round_trips() {
    use crate::AutoFilterParams;
    use nice_plug::prelude::*;
    use std::sync::atomic::Ordering;

    let params = AutoFilterParams::default();
    params.advanced_view.store(true, Ordering::Relaxed);
    *params.user_preset.write().unwrap() = "My Sweep".to_owned();
    let saved = params.serialize_fields();
    let restored = AutoFilterParams::default();
    restored.deserialize_fields(&saved);
    assert!(restored.advanced_view.load(Ordering::Relaxed));
    assert_eq!(*restored.user_preset.read().unwrap(), "My Sweep");
    // Every parameter id is unique, so the host can't confuse two of them.
    let map = params.param_map();
    let mut ids: Vec<_> = map.iter().map(|(id, _, _)| id.clone()).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), map.len());
}
