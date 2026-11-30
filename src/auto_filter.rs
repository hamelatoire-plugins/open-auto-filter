//! The auto filter: drive, the filter, and its cutoff moved by the LFO and the envelope
//! follower, in octaves (ADR 0006), then the dry/wet mix and output gain.

use crate::envelope::Follower;
use crate::filter::{self, Filter, Mode, Slope};
use crate::lfo::{shape_value, Lfo, Random, Rate, Shape, Transport};

pub const MAX_CHANNELS: usize = 2;
/// The most drive, in dB.
pub const MAX_DRIVE_DB: f32 = 24.0;
/// How long the LFO's output takes to move, so a square or sample & hold doesn't click.
const LFO_SLEW_MS: f32 = 1.0;

/// The settings that change only between blocks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockSettings {
    pub mode: Mode,
    pub slope: Slope,
    pub shape: Shape,
    pub rate: Rate,
    /// Where the LFO's cycle starts, 0 to 1.
    pub phase_offset: f32,
    /// How far ahead the right channel's LFO runs of the left's, 0 to 1.
    pub stereo_phase: f32,
    pub retrigger: bool,
    pub attack_ms: f32,
    pub release_ms: f32,
}

impl Default for BlockSettings {
    fn default() -> Self {
        Self {
            mode: Mode::LowPass,
            slope: Slope::Db12,
            shape: Shape::Sine,
            rate: Rate::Hz(1.0),
            phase_offset: 0.0,
            stereo_phase: 0.0,
            retrigger: true,
            attack_ms: 10.0,
            release_ms: 150.0,
        }
    }
}

/// The settings that are smoothed, so they can change every sample.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SampleSettings {
    pub cutoff_hz: f32,
    /// 0 to 1.
    pub resonance: f32,
    pub drive_db: f32,
    /// How far the LFO moves the cutoff each way, in octaves.
    pub lfo_depth: f32,
    /// How far a full envelope moves the cutoff, in octaves, up or (negative) down.
    pub env_amount: f32,
    /// 0 is dry, 1 is wet.
    pub mix: f32,
    /// Linear.
    pub output_gain: f32,
}

impl Default for SampleSettings {
    fn default() -> Self {
        Self {
            cutoff_hz: 1000.0,
            resonance: 0.0,
            drive_db: 0.0,
            lfo_depth: 0.0,
            env_amount: 0.0,
            mix: 1.0,
            output_gain: 1.0,
        }
    }
}

/// What one sample did, for the editor.
#[derive(Clone, Copy, Debug, Default)]
pub struct Frame {
    /// Each channel's cutoff after modulation, in Hz.
    pub cutoff: [f32; MAX_CHANNELS],
    /// The LFO's value on each channel, -1 to 1.
    pub lfo: [f32; MAX_CHANNELS],
    /// The envelope follower's amount, 0 to 1.
    pub envelope: f32,
}

/// The cutoff after moving `base_hz` by `octaves`, clamped to the safe range.
pub fn modulated_cutoff(base_hz: f32, octaves: f32, sample_rate: f32) -> f32 {
    let octaves = if octaves.is_finite() { octaves.clamp(-20.0, 20.0) } else { 0.0 };
    filter::clamp_cutoff(base_hz * octaves.exp2(), sample_rate)
}

/// Soft saturation, `drive_db` of gain into a tanh and back out, faded in over the range so
/// 0 dB is exactly clean.
#[inline]
pub fn drive(x: f32, drive_db: f32) -> f32 {
    if drive_db <= 0.0 {
        return x;
    }
    let g = 10f32.powf(drive_db / 20.0);
    let amount = (drive_db / MAX_DRIVE_DB).min(1.0);
    x + ((g * x).tanh() / g - x) * amount
}

pub struct AutoFilter {
    sample_rate: f32,
    block: BlockSettings,
    lfo: Lfo,
    random: [Random; MAX_CHANNELS],
    held: [f32; MAX_CHANNELS],
    last_phase: [f64; MAX_CHANNELS],
    lfo_out: [f32; MAX_CHANNELS],
    lfo_slew: f32,
    follower: Follower,
    filters: [Filter; MAX_CHANNELS],
}

impl AutoFilter {
    pub fn new(sample_rate: f32) -> Self {
        let mut f = Self {
            sample_rate,
            block: BlockSettings::default(),
            lfo: Lfo::default(),
            random: [Random::new(0x9E37_79B9), Random::new(0x85EB_CA6B)],
            held: [0.0; MAX_CHANNELS],
            last_phase: [0.0; MAX_CHANNELS],
            lfo_out: [0.0; MAX_CHANNELS],
            lfo_slew: crate::envelope::coefficient(LFO_SLEW_MS, sample_rate),
            follower: Follower::default(),
            filters: [Filter::default(); MAX_CHANNELS],
        };
        f.set_block(&BlockSettings::default(), &Transport::default());
        f
    }

    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    /// Applies the settings that change between blocks, and the host's transport.
    pub fn set_block(&mut self, settings: &BlockSettings, transport: &Transport) {
        self.block = *settings;
        self.lfo.begin_block(settings.rate, transport, settings.retrigger, self.sample_rate);
        self.follower.set_times(settings.attack_ms, settings.release_ms, self.sample_rate);
    }

    pub fn reset(&mut self) {
        self.lfo.reset();
        self.follower.reset();
        self.lfo_out = [0.0; MAX_CHANNELS];
        self.last_phase = [0.0; MAX_CHANNELS];
        for f in &mut self.filters {
            f.reset();
        }
    }

    /// The LFO's phase on each channel at the next sample, for the editor.
    pub fn lfo_phases(&self) -> [f64; MAX_CHANNELS] {
        let base = self.lfo.phase() + self.block.phase_offset as f64;
        [base.rem_euclid(1.0), (base + self.block.stereo_phase as f64).rem_euclid(1.0)]
    }

    /// Processes one sample of every channel. `key` drives the envelope follower: the input
    /// itself, or the sidechain.
    #[inline]
    pub fn process(&mut self, s: &SampleSettings, input: &[f32], key: &[f32], output: &mut [f32]) -> Frame {
        let channels = input.len().min(output.len()).min(MAX_CHANNELS);
        let key_peak = key.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        let envelope = self.follower.process(key_peak);
        let q = filter::resonance_to_q(s.resonance);
        let base = self.lfo.advance() + self.block.phase_offset as f64;
        let mut frame = Frame { envelope, ..Frame::default() };

        for c in 0..MAX_CHANNELS {
            let phase = (base + if c == 1 { self.block.stereo_phase as f64 } else { 0.0 }).rem_euclid(1.0);
            if phase < self.last_phase[c] {
                // A new cycle: sample & hold picks its next value.
                self.held[c] = self.random[c].next_value();
            }
            self.last_phase[c] = phase;
            let target = shape_value(self.block.shape, phase, self.held[c]);
            self.lfo_out[c] += (target - self.lfo_out[c]) * self.lfo_slew;
            frame.lfo[c] = self.lfo_out[c];
            let octaves = s.lfo_depth * self.lfo_out[c] + s.env_amount * envelope;
            frame.cutoff[c] = modulated_cutoff(s.cutoff_hz, octaves, self.sample_rate);
        }

        for c in 0..channels {
            let dry = if input[c].is_finite() { input[c] } else { 0.0 };
            let g = filter::warp(frame.cutoff[c], self.sample_rate);
            let (coefs, n) = filter::design(self.block.mode, self.block.slope, g, q);
            let wet = self.filters[c].process(&coefs[..n], drive(dry, s.drive_db));
            self.filters[c].flush();
            output[c] = (dry + (wet - dry) * s.mix) * s.output_gain;
        }
        if channels == 1 {
            frame.cutoff[1] = frame.cutoff[0];
            frame.lfo[1] = frame.lfo[0];
        }
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lfo::Division;

    const SR: f32 = 48_000.0;

    fn sine(freq: f32, len: usize) -> Vec<f32> {
        (0..len).map(|i| (2.0 * std::f32::consts::PI * freq * i as f32 / SR).sin()).collect()
    }

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }

    fn run(af: &mut AutoFilter, s: &SampleSettings, input: &[f32]) -> Vec<f32> {
        input
            .iter()
            .map(|&x| {
                let mut out = [0.0; 2];
                af.process(s, &[x, x], &[x, x], &mut out);
                out[0]
            })
            .collect()
    }

    #[test]
    fn modulation_is_in_octaves() {
        assert!((modulated_cutoff(1000.0, 1.0, SR) - 2000.0).abs() < 0.01);
        assert!((modulated_cutoff(1000.0, -2.0, SR) - 250.0).abs() < 0.01);
        assert_eq!(modulated_cutoff(1000.0, 10.0, SR), filter::max_cutoff(SR));
        assert_eq!(modulated_cutoff(1000.0, -10.0, SR), filter::MIN_CUTOFF);
        assert_eq!(modulated_cutoff(1000.0, f32::NAN, SR), 1000.0);
    }

    #[test]
    fn lfo_sweeps_the_cutoff_symmetrically_in_octaves() {
        let mut af = AutoFilter::new(SR);
        af.set_block(&BlockSettings { rate: Rate::Hz(4.0), ..Default::default() }, &Transport::default());
        let s = SampleSettings { lfo_depth: 2.0, ..Default::default() };
        let (mut lo, mut hi) = (f32::MAX, 0.0f32);
        let mut out = [0.0; 2];
        for _ in 0..24_000 {
            let f = af.process(&s, &[0.0, 0.0], &[0.0, 0.0], &mut out);
            lo = lo.min(f.cutoff[0]);
            hi = hi.max(f.cutoff[0]);
        }
        assert!((hi / 4000.0 - 1.0).abs() < 0.02, "{hi}");
        assert!((lo / 250.0 - 1.0).abs() < 0.02, "{lo}");
    }

    #[test]
    fn stereo_phase_offsets_the_right_channel() {
        let mut af = AutoFilter::new(SR);
        let block = BlockSettings { rate: Rate::Hz(1.0), stereo_phase: 0.5, shape: Shape::Triangle, ..Default::default() };
        af.set_block(&block, &Transport::default());
        let s = SampleSettings { lfo_depth: 1.0, ..Default::default() };
        let mut out = [0.0; 2];
        for _ in 0..12_000 {
            af.process(&s, &[0.0, 0.0], &[0.0, 0.0], &mut out);
        }
        // A quarter cycle in, the triangle is at its top on the left and bottom on the right.
        let f = af.process(&s, &[0.0, 0.0], &[0.0, 0.0], &mut out);
        assert!(f.lfo[0] > 0.98 && f.lfo[1] < -0.98, "{:?}", f.lfo);
        assert!((f.cutoff[0] / f.cutoff[1] - 4.0).abs() < 0.1);
    }

    #[test]
    fn envelope_opens_the_filter_on_loud_input() {
        let mut af = AutoFilter::new(SR);
        af.set_block(&BlockSettings { attack_ms: 1.0, release_ms: 50.0, ..Default::default() }, &Transport::default());
        let s = SampleSettings { cutoff_hz: 200.0, env_amount: 4.0, ..Default::default() };
        let mut out = [0.0; 2];
        let quiet = af.process(&s, &[0.0, 0.0], &[0.0, 0.0], &mut out);
        assert_eq!(quiet.cutoff[0], 200.0);
        let mut f = quiet;
        for x in sine(100.0, 4_800) {
            f = af.process(&s, &[x, x], &[x, x], &mut out);
        }
        assert!(f.envelope > 0.9 && f.cutoff[0] > 2500.0, "{f:?}");
        // A negative amount closes it instead.
        let down = SampleSettings { env_amount: -2.0, cutoff_hz: 2000.0, ..s };
        let f = af.process(&down, &[1.0, 1.0], &[1.0, 1.0], &mut out);
        assert!(f.cutoff[0] < 600.0, "{f:?}");
    }

    #[test]
    fn sidechain_key_drives_the_envelope() {
        let mut af = AutoFilter::new(SR);
        af.set_block(&BlockSettings { attack_ms: 1.0, ..Default::default() }, &Transport::default());
        let s = SampleSettings { cutoff_hz: 200.0, env_amount: 3.0, ..Default::default() };
        let mut out = [0.0; 2];
        let mut f = Frame::default();
        for _ in 0..2_000 {
            f = af.process(&s, &[0.0, 0.0], &[0.8, 0.8], &mut out);
        }
        assert!(f.cutoff[0] > 1200.0);
    }

    #[test]
    fn low_pass_filters_and_mix_blends() {
        let input = sine(8000.0, 48_000);
        let mut af = AutoFilter::new(SR);
        let s = SampleSettings { cutoff_hz: 500.0, ..Default::default() };
        let wet = run(&mut af, &s, &input);
        assert!(rms(&wet[24_000..]) < 0.01);
        let mut af = AutoFilter::new(SR);
        let dry = run(&mut af, &SampleSettings { mix: 0.0, ..s }, &input);
        assert_eq!(dry, input);
        let mut af = AutoFilter::new(SR);
        let quiet = run(&mut af, &SampleSettings { mix: 0.0, output_gain: 0.5, ..s }, &input);
        assert!((rms(&quiet) - 0.5 * rms(&input)).abs() < 1e-4);
    }

    #[test]
    fn drive_is_clean_at_zero_and_bounded() {
        assert_eq!(drive(0.3, 0.0), 0.3);
        assert!((drive(1e-4, 24.0) - 1e-4).abs() < 1e-6);
        for db in [3.0, 12.0, 24.0] {
            assert!(drive(10.0, db) < 10.0);
            assert!(drive(0.9, db) < 0.9);
        }
    }

    #[test]
    fn synced_lfo_locks_to_the_song_position() {
        let mut af = AutoFilter::new(SR);
        let block = BlockSettings { rate: Rate::Sync(Division::Quarter), ..Default::default() };
        let transport = Transport { playing: true, tempo: Some(140.0), pos_beats: Some(10.25) };
        af.set_block(&block, &transport);
        assert!((af.lfo_phases()[0] - 0.25).abs() < 1e-9);
    }

    #[test]
    fn no_nans_from_bad_input_or_extreme_settings() {
        for sr in [22_050.0, 44_100.0, 192_000.0] {
            let mut af = AutoFilter::new(sr);
            for (shape, mode) in [(Shape::SampleAndHold, Mode::LowPass), (Shape::Square, Mode::HighPass), (Shape::SawUp, Mode::BandPass), (Shape::SawDown, Mode::Notch)] {
                let block = BlockSettings { shape, mode, slope: Slope::Db24, rate: Rate::Hz(40.0), stereo_phase: 0.5, ..Default::default() };
                af.set_block(&block, &Transport::default());
                let s = SampleSettings { cutoff_hz: 20_000.0, resonance: 1.0, drive_db: 24.0, lfo_depth: 8.0, env_amount: 8.0, ..Default::default() };
                let mut out = [0.0; 2];
                for i in 0..20_000 {
                    let x = match i % 1000 {
                        0 => f32::NAN,
                        1 => f32::INFINITY,
                        2 => 1e30,
                        _ => ((i * 7919) % 200) as f32 / 100.0 - 1.0,
                    };
                    let f = af.process(&s, &[x, -x], &[x, x], &mut out);
                    assert!(out.iter().all(|v| v.is_finite()), "{shape:?} {mode:?} at {sr}");
                    assert!(f.cutoff.iter().all(|c| *c >= filter::MIN_CUTOFF && *c <= filter::max_cutoff(sr)));
                }
            }
        }
    }

    #[test]
    fn sample_and_hold_changes_once_per_cycle() {
        let mut af = AutoFilter::new(SR);
        af.set_block(&BlockSettings { shape: Shape::SampleAndHold, rate: Rate::Hz(10.0), ..Default::default() }, &Transport::default());
        let s = SampleSettings::default();
        let mut out = [0.0; 2];
        let mut values = Vec::new();
        for i in 0..48_000 {
            let f = af.process(&s, &[0.0, 0.0], &[0.0, 0.0], &mut out);
            // Settled, halfway through each cycle.
            if i % 4_800 == 2_400 {
                values.push(f.lfo[0]);
            }
        }
        values.dedup();
        assert!(values.len() >= 9, "{values:?}");
    }

    #[test]
    fn processing_never_allocates() {
        let mut af = AutoFilter::new(96_000.0);
        nice_assert_no_alloc::assert_no_alloc(|| {
            for i in 0..20_000 {
                if i % 512 == 0 {
                    let block = BlockSettings { shape: Shape::SampleAndHold, rate: Rate::Sync(Division::EighthTriplet), ..Default::default() };
                    af.set_block(&block, &Transport { playing: true, tempo: Some(128.0), pos_beats: Some(i as f64 / 1000.0) });
                }
                let s = SampleSettings { lfo_depth: 3.0, env_amount: -2.0, resonance: 0.8, drive_db: 6.0, ..Default::default() };
                let x = (i as f32 * 0.01).sin();
                let mut out = [0.0; 2];
                af.process(&s, &[x, x], &[x, x], &mut out);
            }
        });
    }
}
