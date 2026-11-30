---
status: accepted (built)
---

# Simple and advanced views

The window has two views, picked with SIMPLE and ADVANCED at the top:

- **Simple** (the default) shows the mode, Cutoff, Resonance, the LFO's Rate (in Hz or synced) and Depth, Mix and Output in one row. The graphs take the height the shape and sidechain buttons gave up.
- **Advanced** adds the slope, Drive, the LFO's shape, Phase, Stereo and Retrigger, and the envelope follower (Amount, Attack, Release and the sidechain switch).

The view only changes what's drawn. Every parameter stays the same in both views: hidden ones keep their values, keep shaping the sound, and stay automatable. Switching views never changes the audio, and the window keeps its size.

When a control the simple view hides is away from its default, the simple view says so in orange under its knobs ("Also set in Advanced: Stereo phase, Envelope"). Clicking that line opens the advanced view. `AutoFilterParams::hidden_changes` decides what counts. Only settings that change the sound count: the LFO's shape, phase, stereo phase and retrigger only while the LFO has some depth, and the envelope's attack, release and sidechain only while its amount isn't zero.

The view is saved with the session in a `#[persist = "advanced_view"]` field, not a parameter, so hosts don't list it among the automatable parameters.

## Considered Options

- **Hide the advanced controls behind a collapsible panel that grows the window:** hosts handle a plugin resizing itself unevenly, and the window size is the user's choice.
- **Reset the hidden controls when switching to simple:** switching views would change the sound, and switching back would lose settings.
- **A parameter for the view:** it would show up in the host's automation list, and automating a view makes no sense.
- **Keep the envelope follower in the simple view:** it is the second half of what an auto filter does, but it needs Amount, Attack, Release and the sidechain together to make sense, and with it the simple row would be as busy as the advanced one. The LFO alone is what most uses start from.
- **Open sessions saved before this change in the advanced view:** sessions don't record which view they were made in, so they can't be told apart from new instances. The hidden-settings warning covers them instead: a session that uses the envelope or a stereo LFO opens in the simple view with those named.

## Consequences

- `advanced_view` is a saved identity like the parameter IDs: renaming it resets every saved session to the simple view.
- A new control has to be put in one view or the other. If it goes in the advanced view only, add it to `hidden_changes`.
- `simple_view_flags_hidden_controls_that_shape_the_sound` and `the_view_is_saved_with_the_session` cover the warning and the saving. How the views look still needs checking in a host or the standalone.
- The pattern is the one Open Compressor uses (its ADR 0012): a persisted view flag, a fixed window size and a warning for hidden settings that are changed.
