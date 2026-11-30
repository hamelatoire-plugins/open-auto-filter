---
status: accepted (built)
---

# A synced LFO follows the song position

With Sync on, the LFO's cycle is a note length (8 bars down to 1/32, each straight, dotted or triplet; a bar is four beats) at the host's tempo. While the host plays and reports its position, each block sets the phase from the song position (`position in beats ÷ cycle length in beats`), so the filter is at the same point of its sweep at the same place in the song on every playback, after every loop and every jump. When the host is stopped, or doesn't report a position, the LFO runs on at the tempo's rate (120 BPM without one). The Phase knob shifts the cycle against the beat, and Stereo runs the right channel's LFO ahead of the left's.

In Hz mode the LFO runs free. Retrigger restarts it from its phase when the transport starts, so a free LFO also starts the same way each time you press play.

## Considered Options

- **Counting the tempo's rate from wherever the LFO was:** drifts against the beat after loops and jumps, and every playback sounds different.
- **Using the host's time signature for bar lengths:** a bar would change length with the signature; note lengths in beats are what people set by ear, and 4/4 covers most music.

## Consequences

- Sample & hold picks a new value whenever a channel's phase wraps, so a jump in the song position can pick an extra one.
- The LFO's output glides over 1 ms, so the square and sample & hold shapes don't click.
