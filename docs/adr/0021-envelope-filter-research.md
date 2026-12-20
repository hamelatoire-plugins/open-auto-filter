---
status: accepted
---

# The envelope filter research from Open Bass Pedalboard: what applies here

Open Bass Pedalboard researched its envelope filter against the classic bass pedals (its ADRs 0015 and 0031) and changed three things: a band-pass with the lows blended back in clean, a log Sens that puts a normal note mid-sweep, and a Decay control. The standalone auto filter is general purpose (drums, pads, a mix), so each idea was checked here and bass-only voicing dropped.

## Log sensitivity: already the design

The pedalboard's linear Sens (`2 + s * 40`) pinned the filter at the top of its sweep for any note above about -27 dBFS, so the sweep followed the player's level more than how hard they hit. It moved to a 30 dB window in dB. This plugin's follower has worked in dB from the start (ADR 0005): -48 dBFS is 0, 0 dBFS is 1, and the Amount knob sets how many octaves that is. A steady -20 dBFS peak sits at 0.58, a loud -6 dBFS at 0.88 with room above it, and a quiet -40 dBFS still at 0.17; every 6 dB moves it the same amount. `a_normal_level_sits_mid_sweep` checks that. No change.

## Decay: already the Release knob

The pedalboard added Decay, how long the filter takes to close after a note (20 ms to 1 s). Here the envelope's Release (5 ms to 5 s) and Attack (0.1 to 500 ms) cover it and more. No change.

## Band-pass with clean lows: not adopted

The pedalboard's band-pass adds a 120 Hz low-pass of the input back into the wet path, because a band-pass removes the fundamental of a low E and the bass loses its weight. That is bass voicing. On a general-purpose filter the band-pass is meant to thin the sound, on a drum bus or a pad as much as a bass. The plugin already has two ways to keep lows: the Low-pass mode, and the Mix knob, which blends the dry signal back in full-range. A fixed 120 Hz blend would change the band-pass for every other use, and it would make the drawn curve and the processed sound differ unless `filter::design` drew it too.

## Not adopted either

- A 1 ms attack option: the Attack knob already goes to 0.1 ms.
- A non-linear (saturating) filter loop: the pedalboard didn't measure one either. The Drive knob saturates before the filter.

## Consequences

- No change to the sound, the parameters or the presets.
- If a "keep lows" option is wanted later, it should be its own control with its own id, off by default, drawn by `filter::design`, and listened to on drums and a mix.
