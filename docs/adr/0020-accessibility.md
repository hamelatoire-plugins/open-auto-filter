---
status: accepted (built)
---

# Accessibility: keyboard, contrast, labels and more than colour

Open Bass Pedalboard's ADR 0068 audited its editor for keyboard use, screen readers, contrast and colour vision. The same gaps were in this editor, which draws its knobs and its filter handle with egui's painter. The arithmetic (`key_step`, WCAG contrast, the Machado 2009 colour-vision simulation and CIE76 ΔE) is copied into `src/accessibility.rs`; the palette tests sit in `editor.rs` beside the constants.

## What was built

- **Contrast.** `DIM` was grey 80, 2.0 to 2.4:1 on the panels, and carried the graph's axis scales, the filter summary and disabled controls. It is now grey 136, the darkest neutral grey that reads at 4.5:1 on the background, the panels and the graphs (`dim_is_the_darkest_grey_that_passes`). Every text colour now passes 4.5:1 on every panel, and the red "nothing routed yet" warning passes on the top bar.
- **Keyboard.** Tab reaches every knob and the filter handle. A focused knob steps by 1 % on an arrow key, 10 % on Page Up or Down, and a tenth as far with Shift. The focused filter handle moves the cutoff with left and right and the resonance with up and down. The mode, slope, shape, sync and view switches are egui buttons, which Space and Enter already press. egui also uses the arrow keys to move focus to a neighbouring widget, so without a guard the first press stepped the knob and left it. The focused control now keeps the arrows (`keep_arrows`: egui's focus lock filter, plus cancelling the planned move, because the filter alone did not hold in the standalone), which `an_arrow_stays_on_the_focused_control` checks.
- **Focus.** A ring in the text colour around the focused knob or handle.
- **Labels.** Each knob and the handle gives egui a `WidgetInfo` with its name and value ("CUTOFF: 800 Hz"). Nothing reaches the OS yet: egui-baseview doesn't bridge AccessKit to the host's window, so a screen reader still sees nothing. That bridge is a separate piece of work, as the pedalboard's ADR says.
- **More than colour.** The left and right channels are blue and purple, about 5 ΔE apart for a deuteranope. The right channel's response curve is now dashed and its LFO dot a ring, and the top line already names both cutoffs ("L … R …"). The knob's two directions, blue and orange, stay over 40 ΔE apart under every simulation. The meters' green, yellow and red come with the peak in dB under them.

## Not built

- The AccessKit bridge, for real screen-reader support.
- A text-size setting. The smallest text is 10 pt (the graph scales).
- The host zoom path is untested.
