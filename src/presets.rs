//! The factory presets (ADR 0013).
//!
//! A preset is a list of parameter values by ID, in plain units (switches 0 or 1, choices by
//! their index). Any parameter a preset leaves out goes back to its default, so applying a
//! preset always lands on the same sound. The editor applies them through the host like any
//! other knob move, so they're undoable and automatable, and it shows a preset's name for as
//! long as every parameter still matches it.

use nice_plug::context::gui::GuiContext;
use nice_plug::prelude::*;

pub struct Preset {
    pub name: &'static str,
    pub description: &'static str,
    pub values: &'static [(&'static str, f32)],
}

// Choice indices, in the order the enums in `lib.rs` declare them.
pub(crate) const LOW_PASS: f32 = 0.0;
pub(crate) const HIGH_PASS: f32 = 1.0;
pub(crate) const BAND_PASS: f32 = 2.0;
pub(crate) const NOTCH: f32 = 3.0;
pub(crate) const DB24: f32 = 1.0;
pub(crate) const TRIANGLE: f32 = 1.0;
pub(crate) const SAW_UP: f32 = 2.0;
pub(crate) const SQUARE: f32 = 4.0;
pub(crate) const SAMPLE_AND_HOLD: f32 = 5.0;
pub(crate) const FOUR_BARS: f32 = 1.0;
pub(crate) const QUARTER: f32 = 8.0;
pub(crate) const EIGHTH: f32 = 11.0;
pub(crate) const EIGHTH_TRIPLET: f32 = 12.0;
pub(crate) const SIXTEENTH: f32 = 14.0;

pub const PRESETS: [Preset; 12] = [
    Preset {
        name: "Slow Sweep",
        description: "A steep low-pass slowly opening and closing over ten seconds",
        values: &[
            ("mode", LOW_PASS), ("slope", DB24), ("cutoff", 900.0), ("resonance", 0.45),
            ("lfo_rate", 0.1), ("lfo_depth", 3.0),
        ],
    },
    Preset {
        name: "Wide Drift",
        description: "A gentle triangle sweep with the channels a quarter-cycle apart, so it moves across the stereo field",
        values: &[
            ("mode", LOW_PASS), ("cutoff", 1_200.0), ("resonance", 0.35),
            ("lfo_shape", TRIANGLE), ("lfo_rate", 0.25), ("lfo_depth", 2.0), ("lfo_stereo", 90.0),
        ],
    },
    Preset {
        name: "Notch Swirl",
        description: "A slow notch drifting through the mids, out of phase between the channels",
        values: &[
            ("mode", NOTCH), ("cutoff", 1_000.0), ("resonance", 0.3),
            ("lfo_rate", 0.2), ("lfo_depth", 2.5), ("lfo_stereo", 90.0),
        ],
    },
    Preset {
        name: "Quarter Wobble",
        description: "A driven, resonant low-pass wobbling once a beat, for basses",
        values: &[
            ("mode", LOW_PASS), ("slope", DB24), ("cutoff", 300.0), ("resonance", 0.6), ("drive", 6.0),
            ("lfo_sync", 1.0), ("lfo_division", QUARTER), ("lfo_depth", 3.0),
        ],
    },
    Preset {
        name: "Eighth Wobble",
        description: "A faster, grittier wobble on eighth notes with more resonance",
        values: &[
            ("mode", LOW_PASS), ("slope", DB24), ("cutoff", 250.0), ("resonance", 0.65), ("drive", 9.0),
            ("lfo_sync", 1.0), ("lfo_division", EIGHTH), ("lfo_depth", 3.5),
        ],
    },
    Preset {
        name: "Triplet Bounce",
        description: "A band-pass bouncing on eighth-note triplets, for a rolling shuffle",
        values: &[
            ("mode", BAND_PASS), ("cutoff", 1_000.0), ("resonance", 0.5),
            ("lfo_shape", TRIANGLE), ("lfo_sync", 1.0), ("lfo_division", EIGHTH_TRIPLET), ("lfo_depth", 2.0),
        ],
    },
    Preset {
        name: "Sixteenth Chop",
        description: "A square LFO slamming a low-pass open and shut on sixteenths, like a rhythmic gate",
        values: &[
            ("mode", LOW_PASS), ("slope", DB24), ("cutoff", 400.0), ("resonance", 0.3),
            ("lfo_shape", SQUARE), ("lfo_sync", 1.0), ("lfo_division", SIXTEENTH), ("lfo_depth", 3.0),
        ],
    },
    Preset {
        name: "Random Steps",
        description: "A resonant band-pass jumping to a new random place every sixteenth",
        values: &[
            ("mode", BAND_PASS), ("cutoff", 1_500.0), ("resonance", 0.6),
            ("lfo_shape", SAMPLE_AND_HOLD), ("lfo_sync", 1.0), ("lfo_division", SIXTEENTH), ("lfo_depth", 2.5),
        ],
    },
    Preset {
        name: "Four-Bar Riser",
        description: "A high-pass climbing over four bars and dropping back, for build-ups",
        values: &[
            ("mode", HIGH_PASS), ("slope", DB24), ("cutoff", 400.0), ("resonance", 0.4),
            ("lfo_shape", SAW_UP), ("lfo_sync", 1.0), ("lfo_division", FOUR_BARS), ("lfo_depth", 3.0),
        ],
    },
    Preset {
        name: "Funk Quack",
        description: "An envelope-following band-pass that quacks on every note, for clean guitar and clavinet-style keys",
        values: &[
            ("mode", BAND_PASS), ("cutoff", 400.0), ("resonance", 0.6),
            ("lfo_depth", 0.0),
            ("env_amount", 3.5), ("env_attack", 2.0), ("env_release", 120.0),
        ],
    },
    Preset {
        name: "Envelope Bloom",
        description: "A dark low-pass that blooms open with the playing and closes slowly behind it",
        values: &[
            ("mode", LOW_PASS), ("slope", DB24), ("cutoff", 250.0), ("resonance", 0.4),
            ("lfo_depth", 0.0),
            ("env_amount", 4.5), ("env_attack", 20.0), ("env_release", 400.0),
        ],
    },
    Preset {
        name: "Dark Pump",
        description: "A low-pass that closes on every hit and opens again after, so loud notes duck the top end",
        values: &[
            ("mode", LOW_PASS), ("cutoff", 8_000.0), ("resonance", 0.2),
            ("lfo_depth", 0.0),
            ("env_amount", -3.0), ("env_attack", 1.0), ("env_release", 250.0),
        ],
    },
];

/// The parameters a preset doesn't set itself: the output stage, which stays where the user
/// put it, and the sidechain switch, which follows how the session is routed.
pub const KEPT: [&str; 3] = ["mix", "output", "env_sidechain"];

impl Preset {
    /// The normalized value this preset gives the parameter, or `None` for one it keeps.
    ///
    /// # Safety
    ///
    /// `param` must point into parameters that are still alive.
    pub unsafe fn target(&self, id: &str, param: ParamPtr) -> Option<f32> {
        if KEPT.contains(&id) {
            return None;
        }
        unsafe {
            Some(match self.values.iter().find(|(i, _)| *i == id) {
                Some(&(_, plain)) => param.preview_normalized(plain),
                None => param.default_normalized_value(),
            })
        }
    }

    /// Whether every parameter matches this preset.
    pub fn matches(&self, params: &dyn Params) -> bool {
        params.param_map().into_iter().all(|(id, ptr, _)| unsafe {
            self.target(&id, ptr).is_none_or(|t| (ptr.unmodulated_normalized_value() - t).abs() < 1e-4)
        })
    }

    /// Sets every parameter through the host, as one gesture per parameter.
    pub fn apply(&self, params: &dyn Params, gui: &GuiContext) {
        for (id, ptr, _) in params.param_map() {
            unsafe {
                if let Some(t) = self.target(&id, ptr) {
                    gui.raw_begin_set_parameter(ptr);
                    gui.raw_set_parameter_normalized(ptr, t);
                    gui.raw_end_set_parameter(ptr);
                }
            }
        }
    }
}

/// The preset the parameters match, if any.
pub fn current(params: &dyn Params) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.matches(params))
}
