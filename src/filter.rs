//! The resonant filter: one or two trapezoidal (TPT, zero-delay-feedback) state-variable stages
//! whose low-pass, band-pass and input are mixed into each mode (ADR 0003).
//!
//! A stage computes a low-pass `v2` and a band-pass `v1` of its input `v0` and outputs
//! `m0·v0 + m1·v1 + m2·v2`. In the analog prototype, normalised so the cutoff is 1, that is
//!
//! ```text
//!         m0·s² + (m0·k + m1)·s + (m0 + m2)
//! H(s) = ─────────────────────────────────
//!                  s² + k·s + 1
//! ```
//!
//! with `k = 1/Q`. The trapezoidal integrators make the digital filter the bilinear transform of
//! it, prewarped with `g = tan(π·f/fs)` so the cutoff lands exactly. The structure has no
//! delay-free loop to approximate and stays stable for any `g > 0` and `k > 0`, even when both
//! change every sample, which is what an auto filter does to them.

use std::f64::consts::PI;

/// The most stages a slope uses: 24 dB/oct is two second-order stages.
pub const MAX_STAGES: usize = 2;
/// The lowest cutoff, in Hz.
pub const MIN_CUTOFF: f32 = 10.0;
/// The highest cutoff, in Hz, at sample rates high enough to reach it.
pub const MAX_CUTOFF: f32 = 22_000.0;
/// The highest cutoff as a fraction of the sample rate: well below Nyquist, where `tan` blows
/// up and the bilinear transform squeezes the response.
pub const MAX_CUTOFF_RATIO: f32 = 0.45;
/// The Q at no resonance: a Butterworth response, no peak.
pub const MIN_Q: f32 = std::f32::consts::FRAC_1_SQRT_2;
/// The Q at full resonance: a narrow, ringing peak about 26 dB high, short of self-oscillation.
pub const MAX_Q: f32 = 20.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    LowPass,
    HighPass,
    BandPass,
    Notch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slope {
    Db12,
    Db24,
}

impl Slope {
    pub fn stages(self) -> usize {
        match self {
            Self::Db12 => 1,
            Self::Db24 => 2,
        }
    }
}

/// The highest cutoff at a sample rate.
pub fn max_cutoff(sample_rate: f32) -> f32 {
    MAX_CUTOFF.min(MAX_CUTOFF_RATIO * sample_rate)
}

/// Clamps a cutoff to the safe range at a sample rate. NaN becomes the lowest cutoff.
pub fn clamp_cutoff(freq: f32, sample_rate: f32) -> f32 {
    if freq.is_nan() {
        return MIN_CUTOFF;
    }
    freq.clamp(MIN_CUTOFF, max_cutoff(sample_rate))
}

/// The Q for a resonance from 0 to 1, spread evenly in log Q so the knob feels even.
pub fn resonance_to_q(resonance: f32) -> f32 {
    let r = resonance.clamp(0.0, 1.0);
    MIN_Q * (MAX_Q / MIN_Q).powf(r)
}

/// One stage's coefficients: `g = tan(π·f/fs)`, the damping `k = 1/Q` and the output mix.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coefs {
    pub g: f32,
    pub k: f32,
    pub m0: f32,
    pub m1: f32,
    pub m2: f32,
}

impl Coefs {
    /// The stage's response at `w = tan(π·f/fs)`, which is where the bilinear transform puts
    /// frequency `f`, as a complex number (re, im).
    pub fn response_at_w(&self, w: f64) -> (f64, f64) {
        let s = w / self.g as f64;
        let (k, m0, m1, m2) = (self.k as f64, self.m0 as f64, self.m1 as f64, self.m2 as f64);
        // (jΩ)² = -Ω², so both polynomials split into real and imaginary parts.
        let (num_re, num_im) = (m0 + m2 - m0 * s * s, (m0 * k + m1) * s);
        let (den_re, den_im) = (1.0 - s * s, k * s);
        let den = den_re * den_re + den_im * den_im;
        (
            (num_re * den_re + num_im * den_im) / den,
            (num_im * den_re - num_re * den_im) / den,
        )
    }
}

/// The prewarped cutoff for `freq`, which should already be clamped.
#[inline]
pub fn warp(freq: f32, sample_rate: f32) -> f32 {
    (std::f32::consts::PI * freq / sample_rate).tan()
}

/// The Q of each of a 24 dB/oct Butterworth low- or high-pass's two sections.
const BUTTERWORTH_4: [f32; 2] = [0.541_196_1, 1.306_563];

/// The stages for a mode and slope at the prewarped cutoff `g` and resonance `q`. Returns them
/// and how many are used.
pub fn design(mode: Mode, slope: Slope, g: f32, q: f32) -> ([Coefs; MAX_STAGES], usize) {
    let n = slope.stages();
    let stage = |q: f32| {
        let k = 1.0 / q;
        let (m0, m1, m2) = match mode {
            // 1 / (s² + ks + 1)
            Mode::LowPass => (0.0, 0.0, 1.0),
            // s² / (s² + ks + 1)
            Mode::HighPass => (1.0, -k, -1.0),
            // ks / (s² + ks + 1): 0 dB at the cutoff whatever the resonance.
            Mode::BandPass => (0.0, k, 0.0),
            // (s² + 1) / (s² + ks + 1)
            Mode::Notch => (1.0, -k, 0.0),
        };
        Coefs { g, k, m0, m1, m2 }
    };
    let mut stages = [stage(q); MAX_STAGES];
    if n == 2 && matches!(mode, Mode::LowPass | Mode::HighPass) {
        // A fourth-order Butterworth, with resonance raising the sharper section's Q: at no
        // resonance it's a plain 24 dB/oct Butterworth.
        stages[0] = stage(BUTTERWORTH_4[0]);
        stages[1] = stage(BUTTERWORTH_4[1] * q / MIN_Q);
    }
    (stages, n)
}

/// The gain in dB of the first `n` stages at `freq`.
pub fn response_db(stages: &[Coefs], freq: f32, sample_rate: f32) -> f32 {
    let w = (PI * (freq as f64 / sample_rate as f64).min(0.4999)).tan();
    let mut power = 1.0;
    for stage in stages {
        let (re, im) = stage.response_at_w(w);
        power *= re * re + im * im;
    }
    (10.0 * power.max(1e-30).log10()) as f32
}

/// One channel's state for one stage: the two integrators.
#[derive(Clone, Copy, Debug, Default)]
pub struct Svf {
    ic1: f32,
    ic2: f32,
}

impl Svf {
    #[inline]
    pub fn process(&mut self, c: &Coefs, v0: f32) -> f32 {
        let a1 = 1.0 / (1.0 + c.g * (c.g + c.k));
        let a2 = c.g * a1;
        let a3 = c.g * a2;
        let v3 = v0 - self.ic2;
        let v1 = a1 * self.ic1 + a2 * v3;
        let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        c.m0 * v0 + c.m1 * v1 + c.m2 * v2
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Flushes values too small to hear, so a decaying filter never runs on denormals, and
    /// clears the state if it ever stops being finite.
    #[inline]
    pub fn flush(&mut self) {
        if !self.ic1.is_finite() || !self.ic2.is_finite() {
            self.reset();
        }
        if self.ic1.abs() < 1e-20 {
            self.ic1 = 0.0;
        }
        if self.ic2.abs() < 1e-20 {
            self.ic2 = 0.0;
        }
    }

    pub fn state(&self) -> (f32, f32) {
        (self.ic1, self.ic2)
    }
}

/// A filter for one channel: the stages in series.
#[derive(Clone, Copy, Debug, Default)]
pub struct Filter {
    stages: [Svf; MAX_STAGES],
}

impl Filter {
    #[inline]
    pub fn process(&mut self, coefs: &[Coefs], x: f32) -> f32 {
        let mut y = x;
        for (svf, c) in self.stages.iter_mut().zip(coefs) {
            y = svf.process(c, y);
        }
        y
    }

    pub fn flush(&mut self) {
        for s in &mut self.stages {
            s.flush();
        }
    }

    pub fn reset(&mut self) {
        for s in &mut self.stages {
            s.reset();
        }
    }

    pub fn stages(&self) -> &[Svf; MAX_STAGES] {
        &self.stages
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 48_000.0;
    const MODES: [Mode; 4] = [Mode::LowPass, Mode::HighPass, Mode::BandPass, Mode::Notch];
    const SLOPES: [Slope; 2] = [Slope::Db12, Slope::Db24];

    fn coefs(mode: Mode, slope: Slope, freq: f32, resonance: f32, sr: f32) -> Vec<Coefs> {
        let (stages, n) = design(mode, slope, warp(clamp_cutoff(freq, sr), sr), resonance_to_q(resonance));
        stages[..n].to_vec()
    }

    fn at(mode: Mode, slope: Slope, freq: f32, resonance: f32, probe: f32) -> f32 {
        response_db(&coefs(mode, slope, freq, resonance, SR), probe, SR)
    }

    /// The response measured from the impulse response, by its discrete-time Fourier transform.
    fn measured_db(c: &[Coefs], probe: f32, sr: f32) -> f32 {
        let mut filter = Filter::default();
        let w = 2.0 * std::f64::consts::PI * probe as f64 / sr as f64;
        let (mut re, mut im) = (0.0, 0.0);
        for n in 0..1 << 16 {
            let h = filter.process(c, if n == 0 { 1.0 } else { 0.0 }) as f64;
            re += h * (w * n as f64).cos();
            im -= h * (w * n as f64).sin();
        }
        (10.0 * (re * re + im * im).max(1e-30).log10()) as f32
    }

    #[test]
    fn low_pass_attenuates_highs() {
        for (slope, min_cut) in [(Slope::Db12, 35.0), (Slope::Db24, 75.0)] {
            assert!(at(Mode::LowPass, slope, 1000.0, 0.0, 100.0).abs() < 0.1);
            assert!(at(Mode::LowPass, slope, 1000.0, 0.0, 10_000.0) < -min_cut, "{slope:?}");
            // -3 dB at the cutoff without resonance: Butterworth.
            assert!((at(Mode::LowPass, slope, 1000.0, 0.0, 1000.0) + 3.01).abs() < 0.02, "{slope:?}");
        }
    }

    #[test]
    fn high_pass_attenuates_lows() {
        for (slope, min_cut) in [(Slope::Db12, 35.0), (Slope::Db24, 75.0)] {
            assert!(at(Mode::HighPass, slope, 1000.0, 0.0, 15_000.0).abs() < 0.2);
            assert!(at(Mode::HighPass, slope, 1000.0, 0.0, 100.0) < -min_cut, "{slope:?}");
            assert!((at(Mode::HighPass, slope, 1000.0, 0.0, 1000.0) + 3.01).abs() < 0.02, "{slope:?}");
        }
    }

    #[test]
    fn slopes_fall_at_their_rate() {
        for (slope, db) in [(Slope::Db12, 12.04), (Slope::Db24, 24.08)] {
            let per_octave = at(Mode::LowPass, slope, 50.0, 0.0, 800.0) - at(Mode::LowPass, slope, 50.0, 0.0, 1600.0);
            assert!((per_octave - db).abs() < 0.6, "{slope:?}: {per_octave} dB/oct");
        }
    }

    #[test]
    fn band_pass_and_notch_centre_on_the_cutoff() {
        for slope in SLOPES {
            for r in [0.0, 0.5, 1.0] {
                assert!(at(Mode::BandPass, slope, 2000.0, r, 2000.0).abs() < 0.01);
                assert!(at(Mode::BandPass, slope, 2000.0, r, 200.0) < -12.0);
                assert!(at(Mode::BandPass, slope, 2000.0, r, 15_000.0) < -12.0);
                assert!(at(Mode::Notch, slope, 2000.0, r, 2000.0) < -80.0);
                assert!(at(Mode::Notch, slope, 2000.0, r, 100.0).abs() < 0.1);
            }
        }
    }

    #[test]
    fn resonance_makes_a_peak_at_the_cutoff() {
        for slope in SLOPES {
            for mode in [Mode::LowPass, Mode::HighPass] {
                let flat = at(mode, slope, 1000.0, 0.0, 1000.0);
                let half = at(mode, slope, 1000.0, 0.5, 1000.0);
                let full = at(mode, slope, 1000.0, 1.0, 1000.0);
                assert!(flat < half && half < full, "{mode:?} {slope:?}");
                assert!(full > 20.0, "{mode:?} {slope:?}: {full} dB");
                // The peak is at the cutoff: an octave away it's far lower.
                assert!(at(mode, slope, 1000.0, 1.0, 2000.0) < full - 15.0);
                assert!(at(mode, slope, 1000.0, 1.0, 500.0) < full - 15.0);
            }
        }
        // Band-pass resonance narrows the band instead.
        assert!(at(Mode::BandPass, Slope::Db12, 1000.0, 1.0, 1200.0) < at(Mode::BandPass, Slope::Db12, 1000.0, 0.0, 1200.0) - 6.0);
    }

    #[test]
    fn drawn_response_matches_processed_audio() {
        for mode in MODES {
            for slope in SLOPES {
                for &(freq, r) in &[(300.0, 0.0), (2000.0, 0.6), (8000.0, 0.3)] {
                    let c = coefs(mode, slope, freq, r, SR);
                    for probe in [50.0, 300.0, 1000.0, 2000.0, 5000.0, 12_000.0] {
                        let want = response_db(&c, probe, SR);
                        if want < -60.0 {
                            continue;
                        }
                        let got = measured_db(&c, probe, SR);
                        assert!((got - want).abs() < 0.05, "{mode:?} {slope:?} {freq} Hz r {r} at {probe}: {got} vs {want}");
                    }
                }
            }
        }
    }

    #[test]
    fn cutoff_is_clamped_below_nyquist() {
        for sr in [8_000.0, 22_050.0, 44_100.0, 48_000.0, 96_000.0, 192_000.0, 384_000.0] {
            let top = clamp_cutoff(1e9, sr);
            assert!(top <= 0.45 * sr && top <= MAX_CUTOFF);
            assert!(warp(top, sr).is_finite());
            assert_eq!(clamp_cutoff(0.0, sr), MIN_CUTOFF);
            assert_eq!(clamp_cutoff(f32::NAN, sr), MIN_CUTOFF);
        }
    }

    /// A deterministic white noise.
    fn noise(seed: &mut u32) -> f32 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 17;
        *seed ^= *seed << 5;
        *seed as f32 / u32::MAX as f32 * 2.0 - 1.0
    }

    #[test]
    fn stable_at_max_resonance_and_extreme_cutoffs() {
        for sr in [22_050.0, 44_100.0, 96_000.0, 192_000.0] {
            for mode in MODES {
                for slope in SLOPES {
                    let mut filter = Filter::default();
                    let mut seed = 1u32;
                    let mut peak = 0.0f32;
                    let len = sr as usize;
                    for i in 0..len {
                        // Sweep from the bottom to the top of the range and back, 20 times a
                        // second, with every other second-long stretch pinned at an extreme.
                        let t = i as f32 / sr;
                        let sweep = 0.5 - 0.5 * (2.0 * std::f32::consts::PI * 20.0 * t).cos();
                        let freq = match (i * 4 / len) % 4 {
                            0 => MIN_CUTOFF,
                            1 => 1e9,
                            _ => MIN_CUTOFF * (max_cutoff(sr) / MIN_CUTOFF).powf(sweep),
                        };
                        let (c, n) = design(mode, slope, warp(clamp_cutoff(freq, sr), sr), resonance_to_q(1.0));
                        let y = filter.process(&c[..n], noise(&mut seed));
                        filter.flush();
                        assert!(y.is_finite(), "{mode:?} {slope:?} at {sr}");
                        peak = peak.max(y.abs());
                    }
                    assert!(peak < 200.0, "{mode:?} {slope:?} at {sr}: peak {peak}");
                }
            }
        }
    }

    #[test]
    fn decays_to_exact_zero_without_denormals() {
        let c = coefs(Mode::LowPass, Slope::Db24, 50.0, 0.5, SR);
        let mut filter = Filter::default();
        for i in 0..480_000 {
            filter.process(&c, if i < 100 { 1.0 } else { 0.0 });
            filter.flush();
            for s in filter.stages() {
                let (a, b) = s.state();
                assert!(a == 0.0 || a.is_normal());
                assert!(b == 0.0 || b.is_normal());
            }
        }
        assert!(filter.stages().iter().all(|s| s.state() == (0.0, 0.0)), "{:?}", filter.stages());
    }
}
