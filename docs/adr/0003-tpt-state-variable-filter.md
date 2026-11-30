---
status: accepted (built)
---

# The filter is a trapezoidal (TPT) state-variable filter

An auto filter moves its cutoff every sample, often fast and far, with the resonance high. The filter is Zavalishin's topology-preserving-transform state-variable filter (the "zero-delay-feedback" SVF): two trapezoidal integrators with the feedback loop solved exactly each sample. Its low-pass, band-pass and input outputs mix into each mode (low-pass, high-pass, band-pass with 0 dB at the cutoff, notch), and 24 dB/oct is two stages in series: a fourth-order Butterworth for low- and high-pass, with resonance raising the sharper section's Q, and two identical stages for band-pass and notch. It's the same filter as Open Parametric EQ's, cut down to these modes.

Resonance from 0 to 100 % maps evenly in log Q from 0.707 (Butterworth, no peak) to 20 (a peak about 26 dB high). The filter stays linear and never self-oscillates; that keeps it stable for any cutoff and Q, and keeps the curve the editor draws the one applied (`drawn_response_matches_processed_audio`). Drive is a tanh saturator before the filter, faded in so 0 dB is exactly clean.

## Considered Options

- **RBJ biquads:** cheap with fixed coefficients, but moving their coefficients every sample makes them zipper and ring, and at high resonance and fast sweeps they can blow up.
- **A ladder (Moog-style) filter with saturation in the loop:** characterful and self-oscillating, but it only does low-pass well, and its response no longer matches a curve that can be drawn.

## Consequences

- The coefficients (`tan` of the cutoff) are recomputed every sample for each channel, since the cutoff moves every sample.
- Integrator states below 1e-20 are flushed to zero, and a non-finite state is cleared, so silence after a loud resonant sweep never runs on denormals or NaNs.
