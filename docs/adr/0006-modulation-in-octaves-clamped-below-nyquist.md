---
status: accepted (built)
---

# Modulation adds octaves, and the cutoff is clamped below Nyquist

The LFO and the envelope move the cutoff in octaves: `cutoff = knob × 2^(depth × LFO + amount × envelope)`. A sweep in log frequency sounds even, like turning the cutoff knob by hand, and a symmetric LFO moves it as far up as down. LFO Depth is in octaves each way (up to ±6) and Envelope Amount in octaves at full level (±6).

The result is clamped to 10 Hz – 22 kHz, and to 45 % of the sample rate at low sample rates, where `tan(π·f/fs)` would blow up and the bilinear transform would squeeze the response. The knobs themselves are smoothed (the cutoff in log space over 20 ms), so automation and dragging don't zipper.

## Consequences

- The editor draws the curve at each channel's modulated cutoff, read back from the audio thread at the end of each block, with the sweep's range shaded around the knob's cutoff.
