use crate::accessibility::key_step;
use crate::auto_filter::modulated_cutoff;
use crate::filter::{self, MAX_STAGES};
use crate::lfo::{shape_value, Shape};
use crate::presets::{current, KEPT, PRESETS};
use crate::update_check::{self, Notice, Updates};
use crate::user_presets::{Factory, PresetMenu};
use crate::{AutoFilterParams, ModeParam, OpenAutoFilter, ShapeParam, Shared, SlopeParam, FLOOR_DB};
use egui::{self, Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Shape as Path, Stroke, Vec2};
use nice_plug::{context::gui::GuiContext, editor::dpi::LogicalSize, prelude::*};
use nice_plug_egui::{
    create_egui_editor, resizable_window::ResizableWindow, EguiEditor, EguiEditorState,
    EguiNiceSettings, NiceEguiApp, RepaintNotifier,
};
use std::f32::consts::PI;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Instant;

const BACKGROUND: Color32 = Color32::from_rgb(18, 22, 28);
const PANEL: Color32 = Color32::from_rgb(27, 34, 43);
const GRAPH: Color32 = Color32::from_rgb(13, 17, 23);
const GRID: Color32 = Color32::from_rgb(44, 53, 66);
const FAINT: Color32 = Color32::from_rgb(28, 35, 45);
const LABEL: Color32 = Color32::from_rgb(130, 142, 158);
const TEXT: Color32 = Color32::from_gray(220);
const ACCENT: Color32 = Color32::from_rgb(72, 176, 235);
/// The right channel, when it differs from the left.
const RIGHT: Color32 = Color32::from_rgb(190, 120, 235);
const ENVELOPE: Color32 = Color32::from_rgb(240, 160, 70);
const LEVEL: Color32 = Color32::from_rgb(90, 200, 130);
const HOT: Color32 = Color32::from_rgb(235, 80, 70);
/// The quietest text: axis scales, the filter's summary, disabled controls. Grey 136 is the
/// darkest neutral grey that reads at 4.5:1 on every panel (ADR 0020).
const DIM: Color32 = Color32::from_gray(136);

const WINDOW_SIZE: LogicalSize<f32> = LogicalSize::new(1000.0, 620.0);
const MIN_SIZE: LogicalSize<f32> = LogicalSize::new(960.0, 580.0);

const METER_MIN: f32 = -60.0;
const METER_MAX: f32 = 6.0;
const FALL_DB_PER_SECOND: f32 = 30.0;
/// The response graph's ranges.
const FREQ_MIN: f32 = 20.0;
const FREQ_MAX: f32 = 20_000.0;
const DB_MIN: f32 = -48.0;
const DB_MAX: f32 = 30.0;

pub type Editor = EguiEditor<AutoFilterEditor>;

pub fn default_state() -> Arc<EguiEditorState> {
    EguiEditorState::from_size(WINDOW_SIZE, 1.0)
}

pub fn create(
    editor_state: Arc<EguiEditorState>,
    params: Arc<AutoFilterParams>,
    shared: Arc<Shared>,
) -> Option<Editor> {
    create_egui_editor(
        editor_state,
        RepaintNotifier::new(),
        EguiNiceSettings::new().with_resize_hint(ResizeHint::resizable().with_min_logical_size(MIN_SIZE)),
        AutoFilterEditor {
            presets: PresetMenu::new(OpenAutoFilter::NAME, OpenAutoFilter::CLAP_ID, &KEPT, params.user_preset.clone()),
            params,
            shared,
            gui: None,
            meters: Meters::default(),
            updates: Updates::new(),
        },
    )
}

/// The meters as drawn: they jump up to a new peak and fall back slowly.
struct Meters {
    input: [f32; 2],
    output: [f32; 2],
    last: Option<Instant>,
}

impl Default for Meters {
    fn default() -> Self {
        Self { input: [FLOOR_DB; 2], output: [FLOOR_DB; 2], last: None }
    }
}

impl Meters {
    fn update(&mut self, shared: &Shared) {
        let now = Instant::now();
        let fall = self.last.map_or(0.0, |t| (now - t).as_secs_f32()) * FALL_DB_PER_SECOND;
        self.last = Some(now);
        for c in 0..2 {
            self.input[c] = (self.input[c] - fall).max(shared.input_peak[c].swap(FLOOR_DB, Ordering::Relaxed));
            self.output[c] = (self.output[c] - fall).max(shared.output_peak[c].swap(FLOOR_DB, Ordering::Relaxed));
        }
    }
}

pub struct AutoFilterEditor {
    params: Arc<AutoFilterParams>,
    shared: Arc<Shared>,
    /// Only set while the window is open.
    gui: Option<GuiContext>,
    meters: Meters,
    /// The preset menu, with the user presets (ADR 0016).
    presets: PresetMenu,
    /// The opt-in update check (ADR 0017). Lives in the editor only; `process` never sees it.
    updates: Updates,
}

impl NiceEguiApp for AutoFilterEditor {
    fn build(
        &mut self,
        ctx: egui::Context,
        gui: GuiContext,
        _frame: &mut nice_plug_egui::Frame,
    ) -> Result<(), nice_plug_egui::baseview::HandlerError> {
        let mut style = (*ctx.global_style()).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.panel_fill = BACKGROUND;
        style.visuals.selection.bg_fill = ACCENT.gamma_multiply(0.6);
        ctx.set_global_style(style);
        self.gui = Some(gui);
        self.presets.refresh();
        // Only does anything if the user has turned the update check on (ADR 0017).
        self.updates.start();
        Ok(())
    }

    fn editor_closed(&mut self) {
        self.gui = None;
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut nice_plug_egui::Frame) {
        let Some(gui) = self.gui.as_ref() else {
            return;
        };
        let setter = &gui.param_setter();
        let (params, shared) = (&*self.params, &*self.shared);
        self.meters.update(shared);
        let meters = &self.meters;
        let advanced = params.advanced_view.load(Ordering::Relaxed);
        ui.ctx().request_repaint();

        ResizableWindow::new("resize")
            .min_size(Vec2::new(MIN_SIZE.width, MIN_SIZE.height))
            .show(ui, |ui| {
                egui::Frame::default().inner_margin(10.0).show(ui, |ui| {
                    top_bar(ui, gui, setter, params, shared, &mut self.presets, &mut self.updates);
                    ui.add_space(6.0);

                    let full = ui.available_rect_before_wrap();
                    ui.allocate_rect(full, Sense::hover());
                    let gap = 10.0;
                    // The simple view has one row of knobs and a line under it, so the graphs get the rest.
                    let bottom_height = if advanced { 172.0 } else { 150.0 };
                    let bottom = Rect::from_min_max(Pos2::new(full.left(), full.bottom() - bottom_height), full.max);
                    let top = Rect::from_min_max(full.min, Pos2::new(full.right(), bottom.top() - gap));
                    let meters_rect = Rect::from_min_max(Pos2::new(top.right() - 120.0, top.top()), top.max);
                    let lfo_rect = Rect::from_min_max(
                        Pos2::new(meters_rect.left() - gap - 250.0, top.top()),
                        Pos2::new(meters_rect.left() - gap, top.bottom()),
                    );
                    let graph_rect = Rect::from_min_max(top.min, Pos2::new(lfo_rect.left() - gap, top.bottom()));

                    response_graph(ui, setter, graph_rect, params, shared);
                    lfo_view(ui, lfo_rect, params, shared);
                    level_meters(ui, meters_rect, meters, shared);
                    if advanced {
                        controls(ui, setter, bottom, params, shared);
                    } else {
                        simple_controls(ui, setter, bottom, params);
                    }
                });
            });
    }
}

fn set<P: Param>(setter: &ParamSetter, param: &P, value: P::Plain) {
    setter.begin_set_parameter(param);
    setter.set_parameter(param, value);
    setter.end_set_parameter(param);
}

/// Two rows: the title, the view, the preset and what the host is doing; then the filter's
/// mode and, in the advanced view, its slope.
fn top_bar(
    ui: &mut egui::Ui,
    gui: &GuiContext,
    setter: &ParamSetter,
    params: &AutoFilterParams,
    shared: &Shared,
    presets: &mut PresetMenu,
    updates: &mut Updates,
) {
    let advanced = params.advanced_view.load(Ordering::Relaxed);
    ui.horizontal(|ui| {
        ui.label(RichText::new("OPEN AUTO FILTER").size(17.0).strong().color(Color32::from_gray(225)));
        ui.add_space(16.0);
        for (text, value, hover) in [
            ("SIMPLE", false, "The main controls only. The hidden ones keep working as set"),
            ("ADVANCED", true, "Every control: slope, drive, the LFO's shape, phase, stereo and retrigger, and the envelope follower"),
        ] {
            if ui.add_sized([76.0, 22.0], egui::Button::selectable(advanced == value, text)).on_hover_text(hover).clicked() {
                params.advanced_view.store(value, Ordering::Relaxed);
            }
        }
        ui.add_space(20.0);
        ui.label(RichText::new("PRESET").color(LABEL));
        let factory: Vec<Factory> = PRESETS.iter().map(|p| Factory { name: p.name, description: p.description }).collect();
        let selected = current(params).and_then(|c| PRESETS.iter().position(|p| p.name == c.name));
        if let Some(preset) = presets.ui(ui, params, gui, &factory, selected).and_then(|i| PRESETS.get(i)) {
            preset.apply(params, gui);
        }
        ui.add_space(8.0);
        update_menu(ui, updates);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let tempo = shared.tempo.load(Ordering::Relaxed);
            let playing = shared.playing.load(Ordering::Relaxed);
            let text = if tempo > 0.0 { format!("{tempo:.1} BPM") } else { "no host tempo (120 BPM)".to_owned() };
            ui.label(RichText::new(text).color(if playing { ACCENT } else { LABEL }));
            if params.env_sidechain.value() {
                ui.add_space(16.0);
                let (text, color) = if shared.sidechain_connected.load(Ordering::Relaxed) {
                    ("Envelope: sidechain", ENVELOPE)
                } else {
                    ("Envelope: sidechain (nothing routed yet)", HOT)
                };
                ui.label(RichText::new(text).color(color)).on_hover_text("Route a track to this plugin's sidechain input in your host");
            }
        });
    });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let mode = params.mode.value();
        for (m, text, hover) in [
            (ModeParam::LowPass, "LOW-PASS", "Passes what's below the cutoff"),
            (ModeParam::HighPass, "HIGH-PASS", "Passes what's above the cutoff"),
            (ModeParam::BandPass, "BAND-PASS", "Passes a band around the cutoff. Resonance narrows it"),
            (ModeParam::Notch, "NOTCH", "Cuts a band around the cutoff. Resonance narrows it"),
        ] {
            if ui.add_sized([82.0, 22.0], egui::Button::selectable(mode == m, text)).on_hover_text(hover).clicked() && mode != m {
                set(setter, &params.mode, m);
            }
        }
        // The slope is advanced only.
        if advanced {
            ui.add_space(12.0);
        }
        let slope = params.slope.value();
        for (s, text) in [(SlopeParam::Db12, "12 dB"), (SlopeParam::Db24, "24 dB")].into_iter().filter(|_| advanced) {
            if ui
                .add_sized([60.0, 22.0], egui::Button::selectable(slope == s, text))
                .on_hover_text("How steeply the filter cuts, per octave")
                .clicked()
                && slope != s
            {
                set(setter, &params.slope, s);
            }
        }
    });
}

/// The update menu (ADR 0017): the notice when a newer release is out, and the opt-in setting.
/// The text says exactly what is sent. Nothing is downloaded or installed.
fn update_menu(ui: &mut egui::Ui, updates: &mut Updates) {
    let notice: Option<Notice> = updates.visible();
    // A new release lights the menu's text, so the notice doesn't look like the idle menu.
    let label = match &notice {
        Some(_) => RichText::new("New version").color(ENVELOPE).strong(),
        None => RichText::new("Updates"),
    };
    egui::ComboBox::from_id_salt("update-menu").width(110.0).selected_text(label).show_ui(ui, |ui| {
        ui.set_min_width(260.0);
        if let Some(n) = &notice {
            ui.label(format!("{} is out.", n.tag));
            if ui.button("Open release page").clicked() {
                update_check::open_release_page(&n.url);
            }
            if ui.button("Skip this version").clicked() {
                updates.skip(&n.tag);
            }
            if ui.button("Dismiss").clicked() {
                updates.dismiss();
            }
            ui.separator();
        }
        let mut on = updates.state.enabled;
        if ui.checkbox(&mut on, "Check for updates").changed() {
            updates.set_enabled(on);
        }
        ui.label(RichText::new("Off by default. When on, at most once a day, it asks GitHub for the latest release. Sent: your IP address and this plugin's version. Nothing is downloaded or installed.").small());
    });
}

fn x_of_freq(plot: Rect, freq: f32) -> f32 {
    plot.left() + (freq / FREQ_MIN).log10() / (FREQ_MAX / FREQ_MIN).log10() * plot.width()
}

fn freq_of_x(plot: Rect, x: f32) -> f32 {
    FREQ_MIN * (FREQ_MAX / FREQ_MIN).powf(((x - plot.left()) / plot.width()).clamp(0.0, 1.0))
}

/// The filter's response: faint at the knob's cutoff, bright where the LFO and envelope have
/// moved it now, with the LFO's sweep shaded. Drag the handle sideways for the cutoff and up
/// or down for the resonance.
fn response_graph(ui: &mut egui::Ui, setter: &ParamSetter, rect: Rect, params: &AutoFilterParams, shared: &Shared) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, GRAPH);
    let plot = Rect::from_min_max(rect.min + Vec2::new(34.0, 30.0), rect.max - Vec2::new(12.0, 22.0));
    let y_of = |db: f32| plot.bottom() - (db.clamp(DB_MIN, DB_MAX) - DB_MIN) / (DB_MAX - DB_MIN) * plot.height();
    let sample_rate = shared.sample_rate.load(Ordering::Relaxed);

    for freq in [50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10_000.0] {
        let x = x_of_freq(plot, freq);
        painter.line_segment([Pos2::new(x, plot.top()), Pos2::new(x, plot.bottom())], Stroke::new(1.0, FAINT));
        let text = if freq >= 1000.0 { format!("{}k", freq / 1000.0) } else { format!("{freq}") };
        painter.text(Pos2::new(x, plot.bottom() + 4.0), Align2::CENTER_TOP, text, FontId::proportional(10.0), DIM);
    }
    for db in [-36.0, -24.0, -12.0, 0.0, 12.0, 24.0] {
        let y = y_of(db);
        painter.line_segment([Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)], Stroke::new(1.0, if db == 0.0 { GRID } else { FAINT }));
        painter.text(Pos2::new(plot.left() - 6.0, y), Align2::RIGHT_CENTER, format!("{db:.0}"), FontId::proportional(10.0), DIM);
    }

    let base = params.cutoff.value();
    let depth = params.lfo_depth.value();
    let (mode, slope) = (params.mode.value().mode(), params.slope.value().slope());
    let q = filter::resonance_to_q(params.resonance.value());

    // The LFO's sweep.
    if depth > 0.0 {
        let lo = x_of_freq(plot, modulated_cutoff(base, -depth, sample_rate).max(FREQ_MIN));
        let hi = x_of_freq(plot, modulated_cutoff(base, depth, sample_rate).min(FREQ_MAX));
        painter.rect_filled(Rect::from_x_y_ranges(lo..=hi, plot.y_range()), 0.0, ACCENT.gamma_multiply(0.07));
    }

    let curve = |cutoff: f32| -> Vec<Pos2> {
        let (stages, n) = filter::design(mode, slope, filter::warp(filter::clamp_cutoff(cutoff, sample_rate), sample_rate), q);
        let stages: &[filter::Coefs] = &stages[..n.min(MAX_STAGES)];
        let count = plot.width().max(2.0) as usize;
        (0..=count)
            .map(|i| {
                let x = plot.left() + plot.width() * i as f32 / count as f32;
                let freq = freq_of_x(plot, x).min(sample_rate * 0.4999);
                Pos2::new(x, y_of(filter::response_db(stages, freq, sample_rate)))
            })
            .collect()
    };
    painter.add(Path::line(curve(base), Stroke::new(1.5, LABEL.gamma_multiply(0.5))));

    let left = shared.cutoff[0].load(Ordering::Relaxed);
    let right = shared.cutoff[1].load(Ordering::Relaxed);
    let stereo = shared.channels.load(Ordering::Relaxed) > 1 && (left / right - 1.0).abs() > 0.01;
    if stereo {
        // Dashed, so the two channels differ by more than colour (ADR 0020).
        painter.extend(Path::dashed_line(&curve(right), Stroke::new(2.0, RIGHT), 6.0, 4.0));
        let x = x_of_freq(plot, right);
        painter.line_segment([Pos2::new(x, plot.top()), Pos2::new(x, plot.bottom())], Stroke::new(1.0, RIGHT.gamma_multiply(0.4)));
    }
    painter.add(Path::line(curve(left), Stroke::new(2.5, ACCENT)));
    let x = x_of_freq(plot, left);
    painter.line_segment([Pos2::new(x, plot.top()), Pos2::new(x, plot.bottom())], Stroke::new(1.0, ACCENT.gamma_multiply(0.4)));

    // The handle: the knob's cutoff across, the resonance up.
    let handle = Pos2::new(x_of_freq(plot, base), plot.top() + (1.0 - params.resonance.value()) * plot.height() * 0.5 + plot.height() * 0.1);
    let id = ui.scope_id().with("handle");
    let response = ui
        .interact(Rect::from_center_size(handle, Vec2::splat(22.0)), id, Sense::click_and_drag())
        .on_hover_text("Drag sideways to set the cutoff, up or down for the resonance. Double-click to reset both. With focus, the arrow keys move it.");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, format!("Filter handle: cutoff {}, resonance {}", params.cutoff, params.resonance)));
    // With focus, left and right move the cutoff and up and down the resonance (ADR 0020).
    if response.has_focus() {
        keep_arrows(ui, response.id);
        let (across, up) = ui.input(|i| {
            let fine = if i.modifiers.shift { 0.1 } else { 1.0 };
            let across = (i.key_pressed(egui::Key::ArrowRight) as i32 - i.key_pressed(egui::Key::ArrowLeft) as i32) as f32;
            let up = (i.key_pressed(egui::Key::ArrowUp) as i32 - i.key_pressed(egui::Key::ArrowDown) as i32) as f32;
            (across * fine, up * fine)
        });
        for (param, steps) in [(&params.cutoff, across), (&params.resonance, up)] {
            if steps != 0.0 {
                setter.begin_set_parameter(param);
                setter.set_parameter_normalized(param, (param.unmodulated_normalized_value() + steps * crate::accessibility::KEY_STEP).clamp(0.0, 1.0));
                setter.end_set_parameter(param);
            }
        }
    }
    if response.double_clicked() {
        set(setter, &params.cutoff, params.cutoff.default_plain_value());
        set(setter, &params.resonance, params.resonance.default_plain_value());
    } else if response.drag_started() {
        setter.begin_set_parameter(&params.cutoff);
        setter.begin_set_parameter(&params.resonance);
    } else if response.dragged() {
        let delta = response.drag_delta();
        let cutoff = freq_of_x(plot, x_of_freq(plot, params.cutoff.value()) + delta.x);
        setter.set_parameter(&params.cutoff, cutoff);
        let resonance = (params.resonance.value() - delta.y / (plot.height() * 0.5)).clamp(0.0, 1.0);
        setter.set_parameter(&params.resonance, resonance);
    }
    if response.drag_stopped() {
        setter.end_set_parameter(&params.cutoff);
        setter.end_set_parameter(&params.resonance);
    }
    let hot = response.hovered() || response.dragged();
    painter.circle_filled(handle, if hot { 8.0 } else { 6.5 }, Color32::WHITE);
    painter.circle_stroke(handle, 9.5, Stroke::new(1.5, ACCENT));
    if response.has_focus() {
        focus_ring(&painter, handle, 11.0);
    }

    painter.text(rect.left_top() + Vec2::new(12.0, 8.0), Align2::LEFT_TOP, "FILTER", FontId::proportional(12.0), LABEL);
    let now = if stereo {
        format!("now  L {}   R {}", crate::hz_to_string(left), crate::hz_to_string(right))
    } else {
        format!("now  {}", crate::hz_to_string(left))
    };
    painter.text(rect.right_top() + Vec2::new(-12.0, 8.0), Align2::RIGHT_TOP, now, FontId::proportional(12.0), TEXT);
    painter.text(
        rect.left_top() + Vec2::new(70.0, 8.0),
        Align2::LEFT_TOP,
        format!("{}  {}  {}", params.mode, params.slope, crate::hz_to_string(base)),
        FontId::proportional(12.0),
        DIM,
    );
}

/// One cycle of the LFO's shape with a dot where each channel is now, and the envelope.
fn lfo_view(ui: &mut egui::Ui, rect: Rect, params: &AutoFilterParams, shared: &Shared) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, GRAPH);
    let env_height = 46.0;
    let plot = Rect::from_min_max(rect.min + Vec2::new(12.0, 34.0), Pos2::new(rect.right() - 12.0, rect.bottom() - env_height - 18.0));
    let shape = params.lfo_shape.value().shape();
    let y_of = |v: f32| plot.center().y - v * plot.height() * 0.5;
    painter.line_segment([Pos2::new(plot.left(), plot.center().y), Pos2::new(plot.right(), plot.center().y)], Stroke::new(1.0, GRID));
    for v in [-1.0, 1.0] {
        painter.line_segment([Pos2::new(plot.left(), y_of(v)), Pos2::new(plot.right(), y_of(v))], Stroke::new(1.0, FAINT));
    }
    // Sample & hold has no fixed shape: draw an example of steps.
    let example = [0.6, -0.3, 0.9, -0.8, 0.1, -0.5, 0.4, -0.1];
    let value = |phase: f32| match shape {
        Shape::SampleAndHold => example[((phase * example.len() as f32) as usize).min(example.len() - 1)],
        _ => shape_value(shape, phase as f64, 0.0),
    };
    let points: Vec<Pos2> = (0..=400)
        .map(|i| {
            let p = i as f32 / 400.0;
            Pos2::new(plot.left() + p * plot.width(), y_of(value(p)))
        })
        .collect();
    painter.add(Path::line(points, Stroke::new(2.0, ACCENT.gamma_multiply(0.7))));

    let stereo = shared.channels.load(Ordering::Relaxed) > 1;
    for c in (0..if stereo { 2 } else { 1 }).rev() {
        let phase = shared.lfo_phase[c].load(Ordering::Relaxed);
        let v = shared.lfo_value[c].load(Ordering::Relaxed);
        let x = plot.left() + phase * plot.width();
        let color = if c == 0 { ACCENT } else { RIGHT };
        painter.line_segment([Pos2::new(x, plot.top()), Pos2::new(x, plot.bottom())], Stroke::new(1.0, color.gamma_multiply(0.3)));
        // The right channel's dot is a ring, so the two differ by more than colour (ADR 0020).
        if c == 0 {
            painter.circle_filled(Pos2::new(x, y_of(v)), 5.0, color);
        } else {
            painter.circle_stroke(Pos2::new(x, y_of(v)), 4.5, Stroke::new(2.0, color));
        }
    }

    painter.text(rect.left_top() + Vec2::new(12.0, 8.0), Align2::LEFT_TOP, "LFO", FontId::proportional(12.0), LABEL);
    let rate = if params.lfo_sync.value() { params.lfo_division.to_string() } else { params.lfo_rate.to_string() };
    painter.text(
        rect.right_top() + Vec2::new(-12.0, 8.0),
        Align2::RIGHT_TOP,
        format!("{}  {}", params.lfo_shape, rate),
        FontId::proportional(12.0),
        TEXT,
    );

    // The envelope follower's amount.
    let env = shared.envelope.load(Ordering::Relaxed).clamp(0.0, 1.0);
    let bar = Rect::from_min_max(Pos2::new(rect.left() + 12.0, rect.bottom() - env_height + 8.0), Pos2::new(rect.right() - 12.0, rect.bottom() - 14.0));
    painter.text(Pos2::new(bar.left(), bar.top() - 4.0), Align2::LEFT_BOTTOM, "ENVELOPE", FontId::proportional(11.0), LABEL);
    let amount = params.env_amount.value();
    painter.text(
        Pos2::new(bar.right(), bar.top() - 4.0),
        Align2::RIGHT_BOTTOM,
        format!("{amount:+.2} oct at full"),
        FontId::proportional(11.0),
        if amount == 0.0 { DIM } else { TEXT },
    );
    painter.rect_filled(bar, 2.0, PANEL);
    let fill = Rect::from_min_max(bar.min, Pos2::new(bar.left() + env * bar.width(), bar.bottom()));
    painter.rect_filled(fill, 2.0, if amount == 0.0 { DIM } else { ENVELOPE });
}

fn level_meters(ui: &mut egui::Ui, rect: Rect, meters: &Meters, shared: &Shared) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, PANEL);
    let channels = shared.channels.load(Ordering::Relaxed).clamp(1, 2);
    let bars = Rect::from_min_max(rect.min + Vec2::new(8.0, 30.0), rect.max - Vec2::new(8.0, 28.0));
    let column = bars.width() / 2.0;
    let y_of = |db: f32| bars.bottom() - ((db - METER_MIN) / (METER_MAX - METER_MIN)).clamp(0.0, 1.0) * bars.height();
    for (index, (title, values)) in [("IN", &meters.input), ("OUT", &meters.output)].into_iter().enumerate() {
        let area = Rect::from_min_size(Pos2::new(bars.left() + column * index as f32, bars.top()), Vec2::new(column, bars.height()));
        let width = (column - 14.0) / channels as f32;
        for (c, &db) in values[..channels].iter().enumerate() {
            let left = area.left() + 5.0 + c as f32 * (width + 3.0);
            let bar = Rect::from_min_max(Pos2::new(left, area.top()), Pos2::new(left + width, area.bottom()));
            painter.rect_filled(bar, 2.0, GRAPH);
            let color = if db > 0.0 { HOT } else if db > -6.0 { Color32::from_rgb(230, 200, 80) } else { LEVEL };
            painter.rect_filled(Rect::from_min_max(Pos2::new(bar.left(), y_of(db)), bar.max), 2.0, color);
        }
        let y0 = y_of(0.0);
        painter.line_segment([Pos2::new(area.left() + 3.0, y0), Pos2::new(area.right() - 3.0, y0)], Stroke::new(1.0, LABEL));
        painter.text(Pos2::new(area.center().x, rect.top() + 10.0), Align2::CENTER_TOP, title, FontId::proportional(12.0), LABEL);
        let peak = values[..channels].iter().copied().fold(FLOOR_DB, f32::max);
        let text = if peak <= METER_MIN { "-∞".to_owned() } else { format!("{peak:.1}") };
        painter.text(Pos2::new(area.center().x, rect.bottom() - 8.0), Align2::CENTER_BOTTOM, text, FontId::proportional(12.0), TEXT);
    }
}

/// The four sections of knobs and switches along the bottom.
fn controls(ui: &mut egui::Ui, setter: &ParamSetter, rect: Rect, params: &AutoFilterParams, shared: &Shared) {
    let gap = 10.0;
    let cell = (rect.width() - 3.0 * gap) / 13.0;
    let mut left = rect.left();
    let mut section = |cells: f32| {
        let r = Rect::from_min_max(Pos2::new(left, rect.top()), Pos2::new(left + cells * cell, rect.bottom()));
        left = r.right() + gap;
        r
    };
    let filter_rect = section(3.0);
    let lfo_rect = section(5.0);
    let env_rect = section(3.0);
    let out_rect = section(2.0);
    let knob_area = |r: Rect, i: usize| Rect::from_min_size(Pos2::new(r.left() + cell * i as f32, r.top() + 26.0), Vec2::new(cell, 84.0));
    let below = |r: Rect| Rect::from_min_max(Pos2::new(r.left() + 10.0, r.top() + 118.0), r.max - Vec2::new(10.0, 8.0));

    for (r, title) in [(filter_rect, "FILTER"), (lfo_rect, "LFO"), (env_rect, "ENVELOPE FOLLOWER"), (out_rect, "OUTPUT")] {
        ui.painter().rect_filled(r, 6.0, PANEL);
        ui.painter().text(r.left_top() + Vec2::new(12.0, 8.0), Align2::LEFT_TOP, title, FontId::proportional(12.0), LABEL);
    }

    knob(ui, setter, &params.cutoff, "CUTOFF", CUTOFF_HOVER, true, 0.0, knob_area(filter_rect, 0));
    knob(ui, setter, &params.resonance, "RESONANCE", RESONANCE_HOVER, true, 0.0, knob_area(filter_rect, 1));
    knob(ui, setter, &params.drive, "DRIVE", "Soft saturation before the filter. 0 dB is clean", true, 0.0, knob_area(filter_rect, 2));

    rate_knob(ui, setter, params, knob_area(lfo_rect, 0));
    knob(ui, setter, &params.lfo_depth, "DEPTH", DEPTH_HOVER, true, 0.0, knob_area(lfo_rect, 1));
    knob(ui, setter, &params.lfo_phase, "PHASE", "Where in its cycle the LFO starts, and where it sits on the beat when synced", true, 0.0, knob_area(lfo_rect, 2));
    knob(ui, setter, &params.lfo_stereo, "STEREO", "How far ahead the right channel's LFO runs of the left's. 180° moves them in opposite directions", shared.channels.load(Ordering::Relaxed) > 1, 0.0, knob_area(lfo_rect, 3));
    {
        let area = Rect::from_min_max(Pos2::new(lfo_rect.left() + cell * 4.0, lfo_rect.top() + 26.0), Pos2::new(lfo_rect.right() - 8.0, lfo_rect.top() + 110.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
        child.spacing_mut().item_spacing = Vec2::new(4.0, 6.0);
        let w = area.width() - 4.0;
        sync_buttons(&mut child, setter, params, w);
        let retrigger = params.lfo_retrigger.value();
        if child
            .add_sized([w, 22.0], egui::Button::selectable(retrigger, "RETRIG"))
            .on_hover_text("Restart the LFO from its phase when the transport starts")
            .clicked()
        {
            set(setter, &params.lfo_retrigger, !retrigger);
        }
    }
    {
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(below(lfo_rect)));
        child.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
        let current = params.lfo_shape.value();
        let row = below(lfo_rect);
        let w = (row.width() - 5.0 * 4.0) / 6.0;
        for (i, (s, text, hover)) in [
            (ShapeParam::Sine, "SINE", "A smooth sweep"),
            (ShapeParam::Triangle, "TRI", "A straight sweep up and down"),
            (ShapeParam::SawUp, "SAW UP", "Rises, then drops back"),
            (ShapeParam::SawDown, "SAW DN", "Drops, then jumps back up"),
            (ShapeParam::Square, "SQR", "Jumps between the top and bottom"),
            (ShapeParam::SampleAndHold, "S&H", "Sample & hold: a random cutoff each cycle"),
        ]
        .into_iter()
        .enumerate()
        {
            let r = Rect::from_min_size(Pos2::new(row.left() + i as f32 * (w + 4.0), row.top()), Vec2::new(w, 26.0));
            if child.put(r, egui::Button::selectable(current == s, text).wrap_mode(egui::TextWrapMode::Extend)).on_hover_text(hover).clicked() && current != s {
                set(setter, &params.lfo_shape, s);
            }
        }
    }

    knob(ui, setter, &params.env_amount, "AMOUNT", "How far the envelope moves the cutoff at full level, in octaves. Negative closes the filter as the level rises", true, 0.5, knob_area(env_rect, 0));
    knob(ui, setter, &params.env_attack, "ATTACK", "How fast the envelope follows a rise in level", true, 0.0, knob_area(env_rect, 1));
    knob(ui, setter, &params.env_release, "RELEASE", "How fast the envelope falls back", true, 0.0, knob_area(env_rect, 2));
    {
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(below(env_rect)));
        child.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
        let external = params.env_sidechain.value();
        let w = (below(env_rect).width() - 4.0) / 2.0;
        let hover = "What the envelope follows: this track, or the sidechain input your host routes to it";
        child.horizontal(|ui| {
            if ui.add_sized([w, 26.0], egui::Button::selectable(!external, "INPUT")).on_hover_text(hover).clicked() && external {
                set(setter, &params.env_sidechain, false);
            }
            if ui.add_sized([w, 26.0], egui::Button::selectable(external, "SIDECHAIN")).on_hover_text(hover).clicked() && !external {
                set(setter, &params.env_sidechain, true);
            }
        });
    }

    output_knobs(ui, setter, params, knob_area(out_rect, 0), knob_area(out_rect, 1));
}

/// The simple view's controls: cutoff and resonance, the LFO's rate and depth, mix and output,
/// and a warning under them when a control it hides is shaping the sound.
fn simple_controls(ui: &mut egui::Ui, setter: &ParamSetter, rect: Rect, params: &AutoFilterParams) {
    let gap = 10.0;
    let panels = Rect::from_min_size(rect.min, Vec2::new(rect.width(), 118.0));
    let cell = (panels.width() - 2.0 * gap) / 7.0;
    let mut left = panels.left();
    let mut section = |cells: f32| {
        let r = Rect::from_min_max(Pos2::new(left, panels.top()), Pos2::new(left + cells * cell, panels.bottom()));
        left = r.right() + gap;
        r
    };
    let filter_rect = section(2.0);
    let lfo_rect = section(3.0);
    let out_rect = section(2.0);
    let knob_area = |r: Rect, i: usize| Rect::from_min_size(Pos2::new(r.left() + cell * i as f32, r.top() + 26.0), Vec2::new(cell, 84.0));

    for (r, title) in [(filter_rect, "FILTER"), (lfo_rect, "LFO"), (out_rect, "OUTPUT")] {
        ui.painter().rect_filled(r, 6.0, PANEL);
        ui.painter().text(r.left_top() + Vec2::new(12.0, 8.0), Align2::LEFT_TOP, title, FontId::proportional(12.0), LABEL);
    }

    knob(ui, setter, &params.cutoff, "CUTOFF", CUTOFF_HOVER, true, 0.0, knob_area(filter_rect, 0));
    knob(ui, setter, &params.resonance, "RESONANCE", RESONANCE_HOVER, true, 0.0, knob_area(filter_rect, 1));
    rate_knob(ui, setter, params, knob_area(lfo_rect, 0));
    knob(ui, setter, &params.lfo_depth, "DEPTH", DEPTH_HOVER, true, 0.0, knob_area(lfo_rect, 1));
    {
        let column = knob_area(lfo_rect, 2);
        let w = column.width().min(96.0);
        let area = Rect::from_center_size(Pos2::new(column.center().x, column.top() + 26.0), Vec2::new(w, 52.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
        child.spacing_mut().item_spacing = Vec2::new(4.0, 6.0);
        sync_buttons(&mut child, setter, params, w);
    }
    output_knobs(ui, setter, params, knob_area(out_rect, 0), knob_area(out_rect, 1));

    let hidden = params.hidden_changes();
    if !hidden.is_empty() {
        let line = Rect::from_min_max(Pos2::new(rect.left() + 4.0, panels.bottom() + 8.0), rect.max);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(line));
        let text = format!("Also set in Advanced: {}", hidden.join(", "));
        let label = egui::Label::new(RichText::new(text).size(12.0).color(ENVELOPE)).truncate().sense(Sense::click());
        if child.add(label).on_hover_text("These controls are hidden here but still shape the sound. Click to show them").clicked() {
            params.advanced_view.store(true, Ordering::Relaxed);
        }
    }
}

const CUTOFF_HOVER: &str = "The filter's cutoff (or centre) frequency, before the LFO and envelope move it";
const RESONANCE_HOVER: &str = "A peak at the cutoff. On band-pass and notch, it narrows the band";
const DEPTH_HOVER: &str = "How far the LFO moves the cutoff each way, in octaves";

/// The LFO's rate: a note length when synced, Hz otherwise.
fn rate_knob(ui: &mut egui::Ui, setter: &ParamSetter, params: &AutoFilterParams, area: Rect) {
    if params.lfo_sync.value() {
        knob(ui, setter, &params.lfo_division, "RATE", "The LFO's cycle as a note length at the host's tempo. A bar is four beats", true, 0.0, area);
    } else {
        knob(ui, setter, &params.lfo_rate, "RATE", "The LFO's speed in cycles per second", true, 0.0, area);
    }
}

/// The Hz and SYNC switches, one above the other, `width` wide.
fn sync_buttons(ui: &mut egui::Ui, setter: &ParamSetter, params: &AutoFilterParams, width: f32) {
    let sync = params.lfo_sync.value();
    if ui.add_sized([width, 22.0], egui::Button::selectable(!sync, "Hz")).on_hover_text("A free rate in Hz").clicked() && sync {
        set(setter, &params.lfo_sync, false);
    }
    if ui
        .add_sized([width, 22.0], egui::Button::selectable(sync, "SYNC"))
        .on_hover_text("Lock the rate to the host's tempo, and the phase to the song position while it plays")
        .clicked()
        && !sync
    {
        set(setter, &params.lfo_sync, true);
    }
}

fn output_knobs(ui: &mut egui::Ui, setter: &ParamSetter, params: &AutoFilterParams, mix: Rect, output: Rect) {
    knob(ui, setter, &params.mix, "MIX", "The filtered sound against the dry one", true, 0.0, mix);
    let zero = params.output.preview_normalized(0.0);
    knob(ui, setter, &params.output, "OUTPUT", "The level after the filter and mix", true, zero, output);
}

/// A knob with its name and value under it. Drag up and down to turn it (hold Shift for fine
/// steps), double-click to reset it. The arc fills from `origin`, a normalized value.
#[allow(clippy::too_many_arguments)]
fn knob<P: Param>(ui: &mut egui::Ui, setter: &ParamSetter, param: &P, label: &str, hover: &str, enabled: bool, origin: f32, area: Rect) {
    let size = 44.0;
    let knob_rect = Rect::from_center_size(Pos2::new(area.center().x, area.top() + size / 2.0), Vec2::splat(size));
    let id = ui.scope_id().with(label);
    let response = ui.interact(knob_rect, id, Sense::click_and_drag()).on_hover_text(hover);
    // The name and value a screen reader would read, once one is bridged (ADR 0020).
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, enabled, format!("{label}: {param}")));

    if response.double_clicked() {
        set(setter, param, param.default_plain_value());
    } else if response.drag_started() {
        setter.begin_set_parameter(param);
        let start = param.unmodulated_normalized_value();
        ui.data_mut(|d| d.insert_temp(id, start));
    } else if response.dragged() {
        // Accumulate the drag separately, since the parameter rounds to its step size.
        let fine = ui.input(|i| i.modifiers.shift);
        let delta = -response.drag_delta().y / if fine { 1000.0 } else { 200.0 };
        let normalized = ui.data_mut(|d| {
            let value = d.get_temp_mut_or(id, param.unmodulated_normalized_value());
            *value = (*value + delta).clamp(0.0, 1.0);
            *value
        });
        setter.set_parameter_normalized(param, normalized);
    }
    if response.drag_stopped() {
        setter.end_set_parameter(param);
    }
    // With focus, the arrow keys and Page Up and Down turn the knob (ADR 0020).
    if response.has_focus() {
        keep_arrows(ui, response.id);
        let step = key_step(ui);
        if step != 0.0 {
            setter.begin_set_parameter(param);
            setter.set_parameter_normalized(param, (param.unmodulated_normalized_value() + step).clamp(0.0, 1.0));
            setter.end_set_parameter(param);
        }
    }

    let painter = ui.painter();
    let centre = knob_rect.center();
    let radius = size / 2.0 - 3.0;
    let (start, sweep) = (0.75 * PI, 1.5 * PI);
    let arc = |from: f32, to: f32| -> Vec<Pos2> {
        (0..=32)
            .map(|i| centre + Vec2::angled(start + sweep * (from + (to - from) * i as f32 / 32.0)) * radius)
            .collect()
    };
    let value = param.unmodulated_normalized_value();
    let accent = if !enabled {
        DIM
    } else if value < origin {
        ENVELOPE
    } else {
        ACCENT
    };
    painter.add(Path::line(arc(0.0, 1.0), Stroke::new(4.0, GRID)));
    painter.add(Path::line(arc(origin.min(value), origin.max(value)), Stroke::new(4.0, accent)));
    let hovered = response.hovered() || response.dragged();
    painter.circle_filled(centre, radius - 6.0, Color32::from_gray(if hovered { 70 } else { 55 }));
    if response.has_focus() {
        focus_ring(painter, centre, radius + 1.0);
    }
    let angle = start + sweep * value;
    painter.line_segment(
        [centre + Vec2::angled(angle) * (radius - 14.0), centre + Vec2::angled(angle) * (radius - 7.0)],
        Stroke::new(3.0, if enabled { Color32::WHITE } else { DIM }),
    );
    painter.text(
        Pos2::new(area.center().x, knob_rect.bottom() + 5.0),
        Align2::CENTER_TOP,
        label,
        FontId::proportional(12.0),
        if enabled { Color32::from_gray(225) } else { DIM },
    );
    painter.text(
        Pos2::new(area.center().x, knob_rect.bottom() + 21.0),
        Align2::CENTER_TOP,
        param.to_string(),
        FontId::proportional(12.0),
        if enabled { LABEL } else { DIM },
    );
}

/// Keeps the arrow keys on the focused control. egui otherwise also uses them to move focus to
/// a neighbouring widget, so one press would step the knob and leave it.
fn keep_arrows(ui: &egui::Ui, id: egui::Id) {
    let filter = egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() };
    ui.memory_mut(|m| m.set_focus_lock_filter(id, filter));
    // The filter alone did not hold in the standalone, so also cancel the move egui has
    // already planned for this frame. Tab is handled before this and is not affected.
    let arrow = ui.input(|i| {
        [egui::Key::ArrowUp, egui::Key::ArrowDown, egui::Key::ArrowLeft, egui::Key::ArrowRight].iter().any(|&k| i.key_pressed(k))
    });
    if arrow {
        ui.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
    }
}

/// Where keyboard focus is: a ring in the text colour around the focused control (ADR 0020).
fn focus_ring(painter: &egui::Painter, centre: Pos2, radius: f32) {
    painter.circle_stroke(centre, radius + 2.0, Stroke::new(2.0, TEXT));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accessibility::{contrast, delta_e, linear, simulate};

    fn rgb(c: Color32) -> [u8; 3] {
        [c.r(), c.g(), c.b()]
    }

    const PANELS: [Color32; 3] = [BACKGROUND, PANEL, GRAPH];

    #[test]
    fn every_text_colour_reads_at_4_5_to_1_on_every_panel() {
        for (name, colour) in [("DIM", DIM), ("LABEL", LABEL), ("TEXT", TEXT), ("ACCENT", ACCENT), ("RIGHT", RIGHT), ("ENVELOPE", ENVELOPE)] {
            for bg in PANELS {
                let ratio = contrast(rgb(colour), rgb(bg));
                assert!(ratio >= 4.5, "{name} on {bg:?} is {ratio:.2}");
            }
        }
    }

    /// Draws two controls, one above the other, the lower one claiming the arrows.
    fn frame(ctx: &egui::Context, events: Vec<egui::Event>, focus: bool) -> Option<egui::Id> {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(200.0))),
            events,
            focused: true,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            for (name, y) in [("upper", 20.0), ("lower", 80.0)] {
                let rect = Rect::from_min_size(Pos2::new(20.0, y), Vec2::splat(30.0));
                let response = ui.interact(rect, egui::Id::unique(name), Sense::click_and_drag());
                if name == "lower" {
                    if focus {
                        response.request_focus();
                    }
                    if response.has_focus() {
                        keep_arrows(ui, response.id);
                    }
                }
            }
        });
        // Nothing draws the textures in a test.
        output.textures_delta.clear();
        ctx.memory(|m| m.focused())
    }

    fn arrow_up() -> egui::Event {
        egui::Event::Key { key: egui::Key::ArrowUp, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }
    }

    #[test]
    fn an_arrow_stays_on_the_focused_control() {
        let ctx = egui::Context::default();
        let lower = Some(egui::Id::unique("lower"));
        frame(&ctx, vec![], true);
        frame(&ctx, vec![], false);
        frame(&ctx, vec![], false);
        for _ in 0..3 {
            assert_eq!(frame(&ctx, vec![arrow_up()], false), lower);
            assert_eq!(frame(&ctx, vec![], false), lower);
        }
    }

    /// The same when the arrow arrives before the filter was installed.
    #[test]
    fn an_early_arrow_does_not_move_focus_either() {
        let ctx = egui::Context::default();
        let lower = Some(egui::Id::unique("lower"));
        frame(&ctx, vec![], true);
        assert_eq!(frame(&ctx, vec![arrow_up()], false), lower);
        assert_eq!(frame(&ctx, vec![], false), lower);
    }

    #[test]
    fn dim_is_the_darkest_grey_that_passes() {
        let backgrounds = PANELS.map(rgb);
        assert_eq!(crate::accessibility::smallest_grey_for(4.5, &backgrounds), Some(DIM.r()));
    }

    #[test]
    fn the_hot_warning_reads_on_the_header() {
        assert!(contrast(rgb(HOT), rgb(BACKGROUND)) >= 4.5);
    }

    /// The left and right channels are blue and purple, which a deuteranope barely tells apart.
    /// That is why the right channel's curve is dashed and its LFO dot a ring. The knob's two
    /// directions (blue up, orange down) stay apart under every simulation.
    #[test]
    fn colour_pairs_under_colour_vision_deficiency() {
        let deutan = delta_e(simulate(rgb(ACCENT), "deutan"), simulate(rgb(RIGHT), "deutan"));
        assert!(deutan < 10.0, "if this grows, the dashes are no longer the only cue: {deutan:.1}");
        for kind in ["protan", "deutan", "tritan"] {
            let d = delta_e(simulate(rgb(ACCENT), kind), simulate(rgb(ENVELOPE), kind));
            assert!(d > 40.0, "ACCENT and ENVELOPE under {kind}: {d:.1}");
        }
        assert!(delta_e(linear(rgb(ACCENT)), linear(rgb(RIGHT))) > 40.0);
    }
}
