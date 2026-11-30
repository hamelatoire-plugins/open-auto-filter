---
status: accepted (built)
---

# The envelope's sidechain is an auxiliary input

The plugin has a stereo (or mono) sidechain input beside the main one, as in Open Compressor. With the envelope set to Sidechain and something routed to that input, the envelope follows it instead of the track, so a kick can open a pad's filter. With nothing routed, the follower gets silence, and the editor says nothing is routed yet.

## Consequences

- Hosts that don't route sidechains to effects (and the standalone) can't use it; leave the envelope on Input there.
- The AU's sidechain bus comes from the CLAP through clap-wrapper.
