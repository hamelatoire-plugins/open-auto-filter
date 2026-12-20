use nice_plug::prelude::*;
use nice_plug_egui::EguiEditorState;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};

pub mod auto_filter;
mod editor;
pub mod presets;
pub mod accessibility;
pub mod envelope;
pub mod filter;
pub mod lfo;
pub mod update_check;
pub mod user_presets;
#[cfg(test)]
mod host_tests;

use auto_filter::{AutoFilter, BlockSettings, SampleSettings, MAX_CHANNELS, MAX_DRIVE_DB};
use lfo::{Division, Rate, Shape};

/// The meters' floor, in dB.
pub const FLOOR_DB: f32 = -120.0;

pub fn gain_to_db(gain: f32) -> f32 {
    if gain > 0.0 {
        (20.0 * gain.log10()).max(FLOOR_DB)
    } else {
        FLOOR_DB
    }
}

/// What the audio thread hands to the editor.
pub struct Shared {
    /// The peak of each input and output channel since the editor last read it, in dB. The
    /// editor swaps them back to the floor, so peaks between frames aren't lost.
    pub input_peak: [AtomicF32; MAX_CHANNELS],
    pub output_peak: [AtomicF32; MAX_CHANNELS],
    /// Each channel's modulated cutoff at the end of the last block, in Hz.
    pub cutoff: [AtomicF32; MAX_CHANNELS],
    /// Each channel's LFO phase (0 to 1) and value (-1 to 1) at the end of the last block.
    pub lfo_phase: [AtomicF32; MAX_CHANNELS],
    pub lfo_value: [AtomicF32; MAX_CHANNELS],
    /// The envelope follower's amount, 0 to 1.
    pub envelope: AtomicF32,
    pub sample_rate: AtomicF32,
    pub channels: AtomicUsize,
    /// Whether the host feeds the sidechain input anything.
    pub sidechain_connected: AtomicBool,
    /// The host's tempo, or 0 when it gives none.
    pub tempo: AtomicF32,
    pub playing: AtomicBool,
}

impl Default for Shared {
    fn default() -> Self {
        let floor = || AtomicF32::new(FLOOR_DB);
        let pair = |v: f32| [AtomicF32::new(v), AtomicF32::new(v)];
        Self {
            input_peak: [floor(), floor()],
            output_peak: [floor(), floor()],
            cutoff: pair(1000.0),
            lfo_phase: pair(0.0),
            lfo_value: pair(0.0),
            envelope: AtomicF32::new(0.0),
            sample_rate: AtomicF32::new(48_000.0),
            channels: AtomicUsize::new(2),
            sidechain_connected: AtomicBool::new(false),
            tempo: AtomicF32::new(0.0),
            playing: AtomicBool::new(false),
        }
    }
}

fn store_max(atomic: &AtomicF32, value: f32) {
    if value > atomic.load(Ordering::Relaxed) {
        atomic.store(value, Ordering::Relaxed);
    }
}

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeParam {
    #[id = "lp"]
    #[name = "Low-pass"]
    LowPass,
    #[id = "hp"]
    #[name = "High-pass"]
    HighPass,
    #[id = "bp"]
    #[name = "Band-pass"]
    BandPass,
    #[id = "notch"]
    #[name = "Notch"]
    Notch,
}

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlopeParam {
    #[id = "12"]
    #[name = "12 dB/oct"]
    Db12,
    #[id = "24"]
    #[name = "24 dB/oct"]
    Db24,
}

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeParam {
    #[id = "sine"]
    #[name = "Sine"]
    Sine,
    #[id = "triangle"]
    #[name = "Triangle"]
    Triangle,
    #[id = "saw_up"]
    #[name = "Saw up"]
    SawUp,
    #[id = "saw_down"]
    #[name = "Saw down"]
    SawDown,
    #[id = "square"]
    #[name = "Square"]
    Square,
    #[id = "sh"]
    #[name = "Sample & hold"]
    SampleAndHold,
}

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum DivisionParam {
    #[id = "8bar"]
    #[name = "8 bars"]
    Bars8,
    #[id = "4bar"]
    #[name = "4 bars"]
    Bars4,
    #[id = "2bar"]
    #[name = "2 bars"]
    Bars2,
    #[id = "1bar"]
    #[name = "1 bar"]
    Bar1,
    #[id = "2d"]
    #[name = "1/2 dotted"]
    HalfDotted,
    #[id = "2"]
    #[name = "1/2"]
    Half,
    #[id = "2t"]
    #[name = "1/2 triplet"]
    HalfTriplet,
    #[id = "4d"]
    #[name = "1/4 dotted"]
    QuarterDotted,
    #[id = "4"]
    #[name = "1/4"]
    Quarter,
    #[id = "4t"]
    #[name = "1/4 triplet"]
    QuarterTriplet,
    #[id = "8d"]
    #[name = "1/8 dotted"]
    EighthDotted,
    #[id = "8"]
    #[name = "1/8"]
    Eighth,
    #[id = "8t"]
    #[name = "1/8 triplet"]
    EighthTriplet,
    #[id = "16d"]
    #[name = "1/16 dotted"]
    SixteenthDotted,
    #[id = "16"]
    #[name = "1/16"]
    Sixteenth,
    #[id = "16t"]
    #[name = "1/16 triplet"]
    SixteenthTriplet,
    #[id = "32d"]
    #[name = "1/32 dotted"]
    ThirtySecondDotted,
    #[id = "32"]
    #[name = "1/32"]
    ThirtySecond,
    #[id = "32t"]
    #[name = "1/32 triplet"]
    ThirtySecondTriplet,
}

impl ModeParam {
    pub fn mode(self) -> filter::Mode {
        match self {
            Self::LowPass => filter::Mode::LowPass,
            Self::HighPass => filter::Mode::HighPass,
            Self::BandPass => filter::Mode::BandPass,
            Self::Notch => filter::Mode::Notch,
        }
    }
}

impl SlopeParam {
    pub fn slope(self) -> filter::Slope {
        match self {
            Self::Db12 => filter::Slope::Db12,
            Self::Db24 => filter::Slope::Db24,
        }
    }
}

impl ShapeParam {
    pub fn shape(self) -> Shape {
        match self {
            Self::Sine => Shape::Sine,
            Self::Triangle => Shape::Triangle,
            Self::SawUp => Shape::SawUp,
            Self::SawDown => Shape::SawDown,
            Self::Square => Shape::Square,
            Self::SampleAndHold => Shape::SampleAndHold,
        }
    }
}

impl DivisionParam {
    pub fn division(self) -> Division {
        use DivisionParam as D;
        match self {
            D::Bars8 => Division::Bars8,
            D::Bars4 => Division::Bars4,
            D::Bars2 => Division::Bars2,
            D::Bar1 => Division::Bar1,
            D::HalfDotted => Division::HalfDotted,
            D::Half => Division::Half,
            D::HalfTriplet => Division::HalfTriplet,
            D::QuarterDotted => Division::QuarterDotted,
            D::Quarter => Division::Quarter,
            D::QuarterTriplet => Division::QuarterTriplet,
            D::EighthDotted => Division::EighthDotted,
            D::Eighth => Division::Eighth,
            D::EighthTriplet => Division::EighthTriplet,
            D::SixteenthDotted => Division::SixteenthDotted,
            D::Sixteenth => Division::Sixteenth,
            D::SixteenthTriplet => Division::SixteenthTriplet,
            D::ThirtySecondDotted => Division::ThirtySecondDotted,
            D::ThirtySecond => Division::ThirtySecond,
            D::ThirtySecondTriplet => Division::ThirtySecondTriplet,
        }
    }
}

#[derive(Params)]
pub struct AutoFilterParams {
    /// Whether the editor shows every control or only the main ones (ADR 0012). Saved with
    /// the session but not a parameter: it changes nothing in the sound.
    #[persist = "advanced_view"]
    pub advanced_view: Arc<AtomicBool>,
    #[id = "mode"]
    pub mode: EnumParam<ModeParam>,
    #[id = "slope"]
    pub slope: EnumParam<SlopeParam>,
    #[id = "cutoff"]
    pub cutoff: FloatParam,
    /// 0 to 1, spread in log Q from a flat Butterworth to a narrow peak.
    #[id = "resonance"]
    pub resonance: FloatParam,
    #[id = "drive"]
    pub drive: FloatParam,

    #[id = "lfo_shape"]
    pub lfo_shape: EnumParam<ShapeParam>,
    /// Lock the LFO's rate to the host's tempo instead of Hz.
    #[id = "lfo_sync"]
    pub lfo_sync: BoolParam,
    #[id = "lfo_rate"]
    pub lfo_rate: FloatParam,
    #[id = "lfo_division"]
    pub lfo_division: EnumParam<DivisionParam>,
    /// How far the LFO moves the cutoff each way, in octaves.
    #[id = "lfo_depth"]
    pub lfo_depth: FloatParam,
    /// Where the cycle starts, in degrees.
    #[id = "lfo_phase"]
    pub lfo_phase: FloatParam,
    /// How far ahead the right channel's LFO runs, in degrees.
    #[id = "lfo_stereo"]
    pub lfo_stereo: FloatParam,
    /// Restart the LFO when the transport starts.
    #[id = "lfo_retrigger"]
    pub lfo_retrigger: BoolParam,

    /// How far a full envelope moves the cutoff, in octaves.
    #[id = "env_amount"]
    pub env_amount: FloatParam,
    #[id = "env_attack"]
    pub env_attack: FloatParam,
    #[id = "env_release"]
    pub env_release: FloatParam,
    /// Follow the sidechain input instead of the main input.
    #[id = "env_sidechain"]
    pub env_sidechain: BoolParam,

    #[id = "mix"]
    pub mix: FloatParam,
    #[id = "output"]
    pub output: FloatParam,

    /// The user preset last loaded or saved, so the menu still shows it after the editor or
    /// the project is reopened (ADR 0016).
    #[persist = "user-preset"]
    pub user_preset: Arc<RwLock<String>>,
}

fn milliseconds(name: &str, default: f32, min: f32, max: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Skewed { min, max, factor: FloatRange::skew_factor(-2.0) })
        .with_unit(" ms")
        .with_value_to_string(Arc::new(|v| if v < 10.0 { format!("{v:.2}") } else if v < 100.0 { format!("{v:.1}") } else { format!("{v:.0}") }))
}

fn degrees(name: &str) -> FloatParam {
    FloatParam::new(name, 0.0, FloatRange::Linear { min: 0.0, max: 360.0 })
        .with_step_size(1.0)
        .with_unit("°")
}

fn octaves(name: &str, default: f32, min: f32, max: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Linear { min, max })
        .with_smoother(SmoothingStyle::Linear(20.0))
        .with_step_size(0.01)
        .with_unit(" oct")
        .with_value_to_string(Arc::new(|v| format!("{v:+.2}")))
}

pub fn hz_to_string(v: f32) -> String {
    if v >= 1000.0 {
        format!("{:.2} kHz", v / 1000.0)
    } else if v >= 100.0 {
        format!("{v:.0} Hz")
    } else {
        format!("{v:.1} Hz")
    }
}

fn string_to_hz(text: &str) -> Option<f32> {
    let t = text.trim().to_lowercase();
    if let Some(k) = t.strip_suffix("khz").or_else(|| t.strip_suffix('k')) {
        return k.trim().parse::<f32>().ok().map(|v| v * 1000.0);
    }
    t.trim_end_matches("hz").trim().parse().ok()
}

impl Default for AutoFilterParams {
    fn default() -> Self {
        Self {
            advanced_view: Arc::new(AtomicBool::new(false)),
            mode: EnumParam::new("Mode", ModeParam::LowPass),
            slope: EnumParam::new("Slope", SlopeParam::Db12),
            cutoff: FloatParam::new(
                "Cutoff",
                800.0,
                FloatRange::Skewed { min: 20.0, max: 20_000.0, factor: FloatRange::skew_factor(-2.0) },
            )
            .with_smoother(SmoothingStyle::Logarithmic(20.0))
            .with_value_to_string(Arc::new(hz_to_string))
            .with_string_to_value(Arc::new(string_to_hz)),
            resonance: FloatParam::new("Resonance", 0.3, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_smoother(SmoothingStyle::Linear(20.0))
                .with_unit("%")
                .with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_string_to_value(formatters::s2v_f32_percentage()),
            drive: FloatParam::new("Drive", 0.0, FloatRange::Linear { min: 0.0, max: MAX_DRIVE_DB })
                .with_smoother(SmoothingStyle::Linear(20.0))
                .with_step_size(0.1)
                .with_unit(" dB"),

            lfo_shape: EnumParam::new("LFO shape", ShapeParam::Sine),
            lfo_sync: BoolParam::new("LFO sync", false),
            lfo_rate: FloatParam::new(
                "LFO rate",
                1.0,
                FloatRange::Skewed { min: 0.01, max: 40.0, factor: FloatRange::skew_factor(-2.2) },
            )
            .with_unit(" Hz")
            .with_value_to_string(Arc::new(|v| if v < 1.0 { format!("{v:.3}") } else if v < 10.0 { format!("{v:.2}") } else { format!("{v:.1}") })),
            lfo_division: EnumParam::new("LFO sync rate", DivisionParam::Quarter),
            lfo_depth: FloatParam::new("LFO depth", 2.0, FloatRange::Linear { min: 0.0, max: 6.0 })
                .with_smoother(SmoothingStyle::Linear(20.0))
                .with_step_size(0.01)
                .with_unit(" oct")
                .with_value_to_string(Arc::new(|v| format!("±{v:.2}"))),
            lfo_phase: degrees("LFO phase"),
            lfo_stereo: degrees("LFO stereo phase"),
            lfo_retrigger: BoolParam::new("LFO retrigger", true),

            env_amount: octaves("Envelope amount", 0.0, -6.0, 6.0),
            env_attack: milliseconds("Envelope attack", 10.0, 0.1, 500.0),
            env_release: milliseconds("Envelope release", 200.0, 5.0, 5_000.0),
            env_sidechain: BoolParam::new("Envelope sidechain", false),

            mix: FloatParam::new("Mix", 1.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_smoother(SmoothingStyle::Linear(30.0))
                .with_unit("%")
                .with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_string_to_value(formatters::s2v_f32_percentage()),
            output: FloatParam::new("Output", 0.0, FloatRange::Linear { min: -24.0, max: 12.0 })
                .with_smoother(SmoothingStyle::Linear(30.0))
                .with_step_size(0.1)
                .with_unit(" dB"),
            user_preset: Arc::new(RwLock::new(String::new())),
        }
    }
}

impl AutoFilterParams {
    /// The names of the controls only the advanced view shows that are away from their
    /// defaults, so the simple view can say that something it hides is shaping the sound.
    /// The LFO's shape, phase, stereo phase and retrigger only count while the LFO has some
    /// depth, and the envelope's attack, release and sidechain only while it has an amount.
    pub fn hidden_changes(&self) -> Vec<&'static str> {
        fn changed<P: Param>(param: &P) -> bool {
            param.unmodulated_normalized_value() != param.default_normalized_value()
        }
        let lfo = self.lfo_depth.unmodulated_plain_value() != 0.0;
        let envelope = changed(&self.env_amount);
        [
            ("Slope", changed(&self.slope)),
            ("Drive", changed(&self.drive)),
            ("LFO shape", lfo && changed(&self.lfo_shape)),
            ("LFO phase", lfo && changed(&self.lfo_phase)),
            ("Stereo phase", lfo && changed(&self.lfo_stereo)),
            ("Retrigger", lfo && changed(&self.lfo_retrigger)),
            ("Envelope", envelope),
            ("Env attack", envelope && changed(&self.env_attack)),
            ("Env release", envelope && changed(&self.env_release)),
            ("Env sidechain", envelope && changed(&self.env_sidechain)),
        ]
        .into_iter()
        .filter_map(|(name, changed)| changed.then_some(name))
        .collect()
    }

    pub fn rate(&self) -> Rate {
        if self.lfo_sync.value() {
            Rate::Sync(self.lfo_division.value().division())
        } else {
            Rate::Hz(self.lfo_rate.value())
        }
    }

    fn block_settings(&self) -> BlockSettings {
        BlockSettings {
            mode: self.mode.value().mode(),
            slope: self.slope.value().slope(),
            shape: self.lfo_shape.value().shape(),
            rate: self.rate(),
            phase_offset: self.lfo_phase.value() / 360.0,
            stereo_phase: self.lfo_stereo.value() / 360.0,
            retrigger: self.lfo_retrigger.value(),
            attack_ms: self.env_attack.value(),
            release_ms: self.env_release.value(),
        }
    }

    /// The smoothed settings for the next sample, advancing every smoother by one.
    fn next_sample_settings(&self) -> SampleSettings {
        SampleSettings {
            cutoff_hz: self.cutoff.smoothed.next(),
            resonance: self.resonance.smoothed.next(),
            drive_db: self.drive.smoothed.next(),
            lfo_depth: self.lfo_depth.smoothed.next(),
            env_amount: self.env_amount.smoothed.next(),
            mix: self.mix.smoothed.next(),
            output_gain: util::db_to_gain(self.output.smoothed.next()),
        }
    }
}

pub struct OpenAutoFilter {
    params: Arc<AutoFilterParams>,
    editor_state: Arc<EguiEditorState>,
    shared: Arc<Shared>,
    /// Created in `activate()`, once the sample rate is known.
    engine: Option<AutoFilter>,
}

impl Default for OpenAutoFilter {
    fn default() -> Self {
        Self {
            params: Arc::new(AutoFilterParams::default()),
            editor_state: editor::default_state(),
            shared: Arc::new(Shared::default()),
            engine: None,
        }
    }
}

/// The main input and output with a sidechain input of the same width.
const fn layout(channels: u32, sidechain: &'static [NonZeroU32]) -> AudioIOLayout {
    AudioIOLayout {
        main_input_channels: NonZeroU32::new(channels),
        main_output_channels: NonZeroU32::new(channels),
        aux_input_ports: sidechain,
        names: PortNames {
            layout: None,
            main_input: Some("Input"),
            main_output: Some("Output"),
            aux_inputs: &["Sidechain"],
            aux_outputs: &[],
        },
        ..AudioIOLayout::const_default()
    }
}

impl Plugin for OpenAutoFilter {
    const NAME: &'static str = "Open Auto Filter";
    const VENDOR: &'static str = "hamelatoire";
    const URL: &'static str = "";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[
        layout(2, &[new_nonzero_u32(2)]),
        layout(1, &[new_nonzero_u32(1)]),
    ];

    const SAMPLE_ACCURATE_AUTOMATION: bool = false;

    type Editor = editor::Editor;
    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        editor::create(self.editor_state.clone(), self.params.clone(), self.shared.clone())
    }

    fn activate(
        &mut self,
        audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl ActivateContext<Self>,
    ) -> bool {
        self.engine = Some(AutoFilter::new(buffer_config.sample_rate));
        self.shared.sample_rate.store(buffer_config.sample_rate, Ordering::Relaxed);
        let channels = audio_io_layout.main_output_channels.map_or(2, |c| c.get() as usize);
        self.shared.channels.store(channels.min(MAX_CHANNELS), Ordering::Relaxed);
        true
    }

    fn reset(&mut self) {
        if let Some(engine) = self.engine.as_mut() {
            engine.reset();
        }
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let Some(engine) = self.engine.as_mut() else {
            return ProcessStatus::Normal;
        };
        let params = &*self.params;
        let shared = &*self.shared;

        let transport = context.transport();
        let host = lfo::Transport { playing: transport.playing, tempo: transport.tempo, pos_beats: transport.pos_beats() };
        shared.tempo.store(host.tempo.unwrap_or(0.0) as f32, Ordering::Relaxed);
        shared.playing.store(host.playing, Ordering::Relaxed);
        engine.set_block(&params.block_settings(), &host);

        let sidechain = aux.inputs.first().map(|b| b.as_slice_immutable()).filter(|s| !s.is_empty());
        let external = params.env_sidechain.value() && sidechain.is_some();
        if sidechain.is_some_and(|s| s.iter().any(|c| c.iter().any(|&x| x != 0.0))) {
            shared.sidechain_connected.store(true, Ordering::Relaxed);
        }

        let mut input = [0.0; MAX_CHANNELS];
        let mut key = [0.0; MAX_CHANNELS];
        let mut output = [0.0; MAX_CHANNELS];
        let mut in_peak = [0.0f32; MAX_CHANNELS];
        let mut out_peak = [0.0f32; MAX_CHANNELS];
        let mut frame = None;
        for (i, mut samples) in buffer.iter_samples().enumerate() {
            let settings = params.next_sample_settings();
            let channels = samples.len().min(MAX_CHANNELS);
            for c in 0..channels {
                input[c] = samples.get_mut(c).copied().unwrap_or(0.0);
                in_peak[c] = in_peak[c].max(input[c].abs());
            }
            let key_channels = match (external, sidechain) {
                (true, Some(sc)) => {
                    let n = sc.len().min(MAX_CHANNELS);
                    for (c, k) in key[..n].iter_mut().enumerate() {
                        *k = sc[c].get(i).copied().unwrap_or(0.0);
                    }
                    n
                }
                _ => {
                    key[..channels].copy_from_slice(&input[..channels]);
                    channels
                }
            };
            frame = Some(engine.process(&settings, &input[..channels], &key[..key_channels], &mut output[..channels]));
            for c in 0..channels {
                if let Some(sample) = samples.get_mut(c) {
                    *sample = output[c];
                }
                out_peak[c] = out_peak[c].max(output[c].abs());
            }
        }

        for c in 0..MAX_CHANNELS {
            store_max(&shared.input_peak[c], gain_to_db(in_peak[c]));
            store_max(&shared.output_peak[c], gain_to_db(out_peak[c]));
        }
        if let Some(frame) = frame {
            let phases = engine.lfo_phases();
            for (c, phase) in phases.into_iter().enumerate() {
                shared.cutoff[c].store(frame.cutoff[c], Ordering::Relaxed);
                shared.lfo_value[c].store(frame.lfo[c], Ordering::Relaxed);
                shared.lfo_phase[c].store(phase as f32, Ordering::Relaxed);
            }
            shared.envelope.store(frame.envelope, Ordering::Relaxed);
        }
        ProcessStatus::Normal
    }
}

impl ClapPlugin for OpenAutoFilter {
    const CLAP_ID: &'static str = "com.hamelatoire.auto-filter";
    const CLAP_DESCRIPTION: Option<&'static str> =
        Some("A resonant filter swept by a tempo-synced LFO and an envelope follower");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Filter,
        ClapFeature::Mono,
        ClapFeature::Stereo,
    ];
}

impl Vst3Plugin for OpenAutoFilter {
    const VST3_CLASS_ID: [u8; 16] = *b"HamelatoireAflt_";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Fx, Vst3SubCategory::Filter, Vst3SubCategory::Modulation];
}

nice_export_clap!(OpenAutoFilter);
nice_export_vst3!(OpenAutoFilter);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hz_text_round_trips() {
        assert_eq!(hz_to_string(800.0), "800 Hz");
        assert_eq!(hz_to_string(2500.0), "2.50 kHz");
        assert_eq!(hz_to_string(45.0), "45.0 Hz");
        assert_eq!(string_to_hz("2.5 kHz"), Some(2500.0));
        assert_eq!(string_to_hz("2k"), Some(2000.0));
        assert_eq!(string_to_hz("440 Hz"), Some(440.0));
    }

    #[test]
    fn every_division_param_maps_to_its_division() {
        for i in 0..DivisionParam::variants().len() {
            let d = DivisionParam::from_index(i).division();
            assert!(d.beats() > 0.0);
        }
        assert_eq!(DivisionParam::EighthTriplet.division(), Division::EighthTriplet);
    }

    /// Sets a parameter the way a host does.
    fn set_plain<P: Param>(param: &P, value: P::Plain) {
        // SAFETY: the parameter outlives the call, and nothing else reads it meanwhile.
        unsafe { param.as_ptr()._internal_set_normalized_value(param.preview_normalized(value)) };
    }

    #[test]
    fn simple_view_flags_hidden_controls_that_shape_the_sound() {
        let params = AutoFilterParams::default();
        assert!(params.hidden_changes().is_empty());
        // The envelope's timing means nothing while it has no amount.
        set_plain(&params.env_attack, 50.0);
        set_plain(&params.env_sidechain, true);
        assert!(params.hidden_changes().is_empty());
        // Nor does the LFO's shape while it has no depth.
        set_plain(&params.lfo_depth, 0.0);
        set_plain(&params.lfo_shape, ShapeParam::Square);
        assert!(params.hidden_changes().is_empty());
        set_plain(&params.lfo_depth, 1.0);
        set_plain(&params.slope, SlopeParam::Db24);
        set_plain(&params.env_amount, 2.0);
        assert_eq!(params.hidden_changes(), ["Slope", "LFO shape", "Envelope", "Env attack", "Env sidechain"]);
        // Controls the simple view shows don't count.
        set_plain(&params.cutoff, 2000.0);
        set_plain(&params.mix, 0.5);
        assert_eq!(params.hidden_changes().len(), 5);
    }

    #[test]
    fn the_view_is_saved_with_the_session() {
        let params = AutoFilterParams::default();
        params.advanced_view.store(true, Ordering::Relaxed);
        let saved = params.serialize_fields();
        let loaded = AutoFilterParams::default();
        assert!(!loaded.advanced_view.load(Ordering::Relaxed));
        loaded.deserialize_fields(&saved);
        assert!(loaded.advanced_view.load(Ordering::Relaxed));
    }

    /// Sets every parameter to what the preset gives it, the way applying it through the
    /// host does.
    fn load(params: &AutoFilterParams, preset: &presets::Preset) {
        for (id, ptr, _) in params.param_map() {
            // SAFETY: the parameters outlive the call, and nothing else reads them meanwhile.
            unsafe {
                if let Some(t) = preset.target(&id, ptr) {
                    ptr._internal_set_normalized_value(t);
                }
            }
        }
    }

    #[test]
    fn nan_free_through_every_preset() {
        let sr = 48_000.0;
        // Bursts of noise with gaps, so the envelope follower opens and closes.
        let mut seed = 1u32;
        let input: Vec<f32> = (0..sr as usize * 2)
            .map(|i| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let noise = (seed >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0;
                if i % 12_000 < 3_000 { noise * 0.8 } else { 0.0 }
            })
            .collect();
        for preset in &presets::PRESETS {
            let params = AutoFilterParams::default();
            load(&params, preset);
            let mut engine = AutoFilter::new(sr);
            let transport = lfo::Transport { playing: true, tempo: Some(128.0), pos_beats: Some(0.0) };
            engine.set_block(&params.block_settings(), &transport);
            let settings = SampleSettings {
                cutoff_hz: params.cutoff.value(),
                resonance: params.resonance.value(),
                drive_db: params.drive.value(),
                lfo_depth: params.lfo_depth.value(),
                env_amount: params.env_amount.value(),
                mix: params.mix.value(),
                output_gain: util::db_to_gain(params.output.value()),
            };
            let mut out = Vec::with_capacity(input.len() * 2);
            for &x in &input {
                let mut frame = [0.0; 2];
                engine.process(&settings, &[x, x], &[x, x], &mut frame);
                out.extend(frame);
            }
            assert!(out.iter().all(|v| v.is_finite() && (*v == 0.0 || v.abs() > f32::MIN_POSITIVE)), "{}", preset.name);
            assert!(out.iter().any(|&v| v != 0.0), "{}", preset.name);
        }
    }

    #[test]
    fn presets_name_real_parameters_in_range() {
        use presets::*;
        let params = AutoFilterParams::default();
        let map = params.param_map();
        let names: Vec<_> = PRESETS.iter().map(|p| p.name).collect();
        assert_eq!(
            names,
            [
                "Slow Sweep", "Wide Drift", "Notch Swirl", "Quarter Wobble", "Eighth Wobble", "Triplet Bounce",
                "Sixteenth Chop", "Random Steps", "Four-Bar Riser", "Funk Quack", "Envelope Bloom", "Dark Pump",
            ]
        );
        for preset in &PRESETS {
            for &(id, plain) in preset.values {
                let (_, ptr, _) = map.iter().find(|(i, _, _)| i == id).unwrap_or_else(|| panic!("{}: no parameter {id}", preset.name));
                assert!(!KEPT.contains(&id), "{}: sets {id}, which presets keep", preset.name);
                let back = unsafe { ptr.preview_plain(ptr.preview_normalized(plain)) };
                assert!((back - plain).abs() <= plain.abs() * 1e-3 + 1e-3, "{}: {id} = {plain} comes back as {back}", preset.name);
            }
        }
        // The choice indices the presets use are the ones the enums declare.
        let index = |i: f32| i as usize;
        assert_eq!(ModeParam::from_index(index(LOW_PASS)), ModeParam::LowPass);
        assert_eq!(ModeParam::from_index(index(HIGH_PASS)), ModeParam::HighPass);
        assert_eq!(ModeParam::from_index(index(BAND_PASS)), ModeParam::BandPass);
        assert_eq!(ModeParam::from_index(index(NOTCH)), ModeParam::Notch);
        assert_eq!(SlopeParam::from_index(index(DB24)), SlopeParam::Db24);
        assert_eq!(ShapeParam::from_index(index(TRIANGLE)), ShapeParam::Triangle);
        assert_eq!(ShapeParam::from_index(index(SAW_UP)), ShapeParam::SawUp);
        assert_eq!(ShapeParam::from_index(index(SQUARE)), ShapeParam::Square);
        assert_eq!(ShapeParam::from_index(index(SAMPLE_AND_HOLD)), ShapeParam::SampleAndHold);
        assert_eq!(DivisionParam::from_index(index(FOUR_BARS)), DivisionParam::Bars4);
        assert_eq!(DivisionParam::from_index(index(QUARTER)), DivisionParam::Quarter);
        assert_eq!(DivisionParam::from_index(index(EIGHTH)), DivisionParam::Eighth);
        assert_eq!(DivisionParam::from_index(index(EIGHTH_TRIPLET)), DivisionParam::EighthTriplet);
        assert_eq!(DivisionParam::from_index(index(SIXTEENTH)), DivisionParam::Sixteenth);
    }

    #[test]
    fn an_applied_preset_is_recognised_until_a_knob_moves() {
        let params = AutoFilterParams::default();
        assert!(presets::current(&params).is_none());
        for preset in &presets::PRESETS {
            load(&params, preset);
            assert_eq!(presets::current(&params).map(|p| p.name), Some(preset.name));
            // The output stage and the sidechain switch don't count.
            set_plain(&params.mix, 0.3);
            set_plain(&params.env_sidechain, true);
            assert_eq!(presets::current(&params).map(|p| p.name), Some(preset.name));
        }
        set_plain(&params.resonance, 0.99);
        assert!(presets::current(&params).is_none());
    }

    #[test]
    fn rate_follows_the_sync_switch() {
        let params = AutoFilterParams::default();
        assert_eq!(params.rate(), Rate::Hz(1.0));
    }
}
