---
status: accepted (built)
---

# The envelope follower works in decibels

The envelope follower takes the peak of the input (or the sidechain) across channels, smooths it with an attack and a release, and maps its level from -48 dBFS (0) to 0 dBFS (1). The Amount knob says how many octaves a full envelope moves the cutoff, up or (negative) down. Both channels share the one envelope, so the stereo image doesn't wander with the level.

## Considered Options

- **The linear level:** a part 20 dB below full scale would move the cutoff a tenth as far, so the follower would only react to the loudest peaks.
- **A separate sensitivity knob:** one more control; with a dB scale the Amount knob covers it for the material this is used on.

## Consequences

- A signal below -48 dBFS doesn't move the cutoff at all.
