#![forbid(unsafe_code)]

//! Desktop GUI entrypoint for BrownNoiseGenerator.
//!
//! Connects the pure, verifiable `brown_noise_core` library to an `eframe`
//! window with dark and OLED themes, sleep timers, and a morning alarm.

mod ui;

use brown_noise_core::audio::{AudioEngine, Profile, WakeSoundscape};
use brown_noise_core::binaural::{AcousticDeliveryMode, BrainwaveBand};
use brown_noise_core::breath_guide::{BreathingGuideState, BreathingTechnique};
use brown_noise_core::eq_presets::AcousticTargetProfile;
use brown_noise_core::nature::NatureSoundscape;
use brown_noise_core::settings::{sanitize_f32, AppSettings};
use brown_noise_core::sleep_analytics::{
    calculate_secs_to_alarm, calculate_wake_progress, SleepAnalyticsTracker,
};
use eframe::egui;
use jiff::ZonedDateTime;
use std::time::{Duration, Instant};
use ui::{mins_until_time, BackgroundTheme, CosmicStar, Tab, TimerMode};

fn load_app_icon() -> Option<egui::IconData> {
    let icon_bytes = include_bytes!("../assets/icon.png");
    let img = image::load_from_memory_with_format(icon_bytes, image::ImageFormat::Png).ok()?;
    let rgba = img.into_rgba8();
    let (width, height) = rgba.dimensions();
    Some(egui::IconData {
        rgba: rgba.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("BrownNoiseGenerator")
        .with_inner_size([480.0, 720.0])
        .with_min_inner_size([380.0, 520.0])
        .with_max_inner_size([f32::INFINITY, f32::INFINITY])
        .with_resizable(true)
        .with_transparent(true)
        .with_fullsize_content_view(true)
        .with_titlebar_shown(true);

    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(icon);
    }

    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "BrownNoiseGenerator",
        native_options,
        Box::new(|cc| {
            let mut visuals = egui::Visuals::dark();
            visuals.override_text_color = Some(egui::Color32::WHITE);
            visuals.panel_fill = egui::Color32::TRANSPARENT;
            visuals.window_fill = egui::Color32::TRANSPARENT;
            visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::same(24);
            visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(24);
            visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(24);
            visuals.widgets.active.corner_radius = egui::CornerRadius::same(24);
            cc.egui_ctx.set_theme(egui::Theme::Dark);
            cc.egui_ctx.set_visuals_of(egui::Theme::Dark, visuals);

            let mut style = (*cc.egui_ctx.style_of(egui::Theme::Dark)).clone();
            style.spacing.scroll = egui::style::ScrollStyle {
                bar_width: 8.0,
                bar_inner_margin: 2.0,
                bar_outer_margin: 2.0,
                floating: true,
                foreground_color: true,
                ..Default::default()
            };
            cc.egui_ctx.set_style_of(egui::Theme::Dark, style);

            Ok(Box::new(BrownNoiseApp::new()))
        }),
    )
}

pub(crate) struct BrownNoiseApp {
    pub(crate) audio_engine: Option<AudioEngine>,
    pub(crate) volume: f32,
    pub(crate) lpf: f32,
    pub(crate) hpf: f32,
    pub(crate) profile: Profile,
    pub(crate) wake_sound: WakeSoundscape,
    pub(crate) timer_mins: u32,
    pub(crate) timer_mode: TimerMode,
    pub(crate) target_wake_hour: u8,
    pub(crate) target_wake_minute: u8,
    pub(crate) remaining_secs: Option<u32>,
    timer_end_time: Option<Instant>,
    pub(crate) is_night_mode: bool,
    pub(crate) night_mode_entered_at: Instant,
    pub(crate) heartbeat_phase: f32,
    pub(crate) cosmic_rotation: f32,
    pub(crate) undulation_phase: f32,
    last_frame_instant: Instant,
    pub(crate) cosmic_stars: Vec<CosmicStar>,
    pub(crate) preview_end_time: Option<Instant>,
    pub(crate) eq_gains: [f32; 10],
    pub(crate) binaural_band: BrainwaveBand,
    pub(crate) binaural_intensity: f32,
    pub(crate) delivery_mode: AcousticDeliveryMode,
    pub(crate) nature_sound: NatureSoundscape,
    pub(crate) nature_volume: f32,
    pub(crate) sleep_descent_enabled: bool,
    pub(crate) transient_shield_enabled: bool,
    pub(crate) breath_guide: BreathingGuideState,
    pub(crate) acoustic_target: AcousticTargetProfile,
    pub(crate) analytics: SleepAnalyticsTracker,
    pub(crate) bg_toast: Option<(Instant, String)>,
    pub(crate) audio_error: Option<String>,
    pub(crate) bg_theme: BackgroundTheme,
    pub(crate) alarm_enabled: bool,
    pub(crate) wake_hour: u8,
    pub(crate) wake_minute: u8,
    pub(crate) alarm_sounding: bool,
    pub(crate) alarm_dismissed_today: Option<i16>,
    pub(crate) active_tab: Tab,
}

impl BrownNoiseApp {
    fn new() -> Self {
        let saved = AppSettings::load().sanitized();
        let (audio_engine, audio_error) = match AudioEngine::new() {
            Ok(eng) => {
                eng.params.apply_settings(&saved);
                (Some(eng), None)
            }
            Err(err) => (None, Some(err)),
        };

        let mut cosmic_stars = Vec::with_capacity(48);
        for i in 0..48usize {
            cosmic_stars.push(CosmicStar {
                dist: 30.0 + (i as f32 * 5.8) + ((i * 17) % 35) as f32,
                base_angle: (i as f32 * 0.43) % std::f32::consts::TAU,
                brightness: 0.3 + ((i * 11) % 70) as f32 / 100.0,
                size: if i.is_multiple_of(7) { 1.8 } else { 1.1 },
            });
        }

        let mut breath_guide = BreathingGuideState::new();
        breath_guide.technique = BreathingTechnique::from_u8(saved.breathing_technique_code);
        let now = Instant::now();

        Self {
            audio_engine,
            volume: saved.volume,
            lpf: saved.lpf,
            hpf: saved.hpf,
            profile: Profile::from_u8(saved.profile_code),
            wake_sound: WakeSoundscape::from_u8(saved.wake_sound_code),
            timer_mins: saved.timer_mins,
            timer_mode: TimerMode::Duration,
            target_wake_hour: saved.wake_hour,
            target_wake_minute: saved.wake_minute,
            remaining_secs: None,
            timer_end_time: None,
            is_night_mode: false,
            night_mode_entered_at: now,
            heartbeat_phase: 0.0,
            cosmic_rotation: 0.0,
            undulation_phase: 0.0,
            last_frame_instant: now,
            cosmic_stars,
            preview_end_time: None,
            eq_gains: saved.eq_gains,
            binaural_band: BrainwaveBand::from_u8(saved.binaural_band_code),
            binaural_intensity: saved.binaural_intensity,
            delivery_mode: AcousticDeliveryMode::from_u8(saved.delivery_mode_code),
            nature_sound: NatureSoundscape::from_u8(saved.nature_sound_code),
            nature_volume: saved.nature_volume,
            sleep_descent_enabled: saved.sleep_descent_enabled,
            transient_shield_enabled: saved.transient_shield_enabled,
            breath_guide,
            acoustic_target: AcousticTargetProfile::from_u8(saved.acoustic_target_code),
            analytics: SleepAnalyticsTracker::new(),
            bg_toast: None,
            audio_error,
            bg_theme: BackgroundTheme::from_u8(saved.bg_theme_code),
            alarm_enabled: saved.alarm_enabled,
            wake_hour: saved.wake_hour,
            wake_minute: saved.wake_minute,
            alarm_sounding: false,
            alarm_dismissed_today: None,
            active_tab: Tab::Main,
        }
    }

    fn current_settings(&self) -> AppSettings {
        AppSettings {
            volume: self.volume,
            lpf: self.lpf,
            hpf: self.hpf,
            profile_code: self.profile.to_u8(),
            eq_gains: self.eq_gains,
            timer_mins: self.timer_mins,
            binaural_band_code: self.binaural_band.to_u8(),
            binaural_intensity: self.binaural_intensity,
            delivery_mode_code: self.delivery_mode.to_u8(),
            nature_sound_code: self.nature_sound.to_u8(),
            nature_volume: self.nature_volume,
            bg_theme_code: self.bg_theme.to_u8(),
            breathing_technique_code: self.breath_guide.technique.to_u8(),
            acoustic_target_code: self.acoustic_target.to_u8(),
            wake_hour: self.wake_hour,
            wake_minute: self.wake_minute,
            wake_sound_code: self.wake_sound.to_u8(),
            alarm_enabled: self.alarm_enabled,
            sleep_descent_enabled: self.sleep_descent_enabled,
            transient_shield_enabled: self.transient_shield_enabled,
        }
    }

    pub(crate) fn save_settings(&self) {
        self.current_settings().save();
    }

    pub(crate) fn enter_night_mode(&mut self) {
        self.is_night_mode = true;
        self.night_mode_entered_at = Instant::now();
    }

    pub(crate) fn ensure_audio_engine(&mut self) {
        if self.audio_engine.is_some() {
            return;
        }
        match AudioEngine::new() {
            Ok(eng) => {
                eng.params.apply_settings(&self.current_settings());
                self.audio_error = None;
                self.audio_engine = Some(eng);
            }
            Err(err) => {
                self.audio_error = Some(err);
            }
        }
    }

    pub(crate) fn is_playing(&self) -> bool {
        self.audio_engine
            .as_ref()
            .is_some_and(|e| e.params.is_playing())
    }

    pub(crate) fn toggle_play(&mut self) {
        self.ensure_audio_engine();
        let Some(engine) = &self.audio_engine else {
            return;
        };

        let next = !engine.params.is_playing();
        engine.params.set_playing(next);

        if next {
            engine.params.set_fade_mult(1.0);
            self.analytics.start_session();
            self.arm_timer_if_needed();
        } else {
            if self.alarm_sounding {
                self.alarm_sounding = false;
                self.alarm_dismissed_today = Some(ZonedDateTime::now().day_of_year());
            }
            self.timer_end_time = None;
            self.remaining_secs = None;
            engine.params.set_wake_progress(0.0);

            self.analytics.end_session(
                self.profile.title(),
                self.binaural_band != BrainwaveBand::Off,
                self.nature_sound != NatureSoundscape::Off,
            );
        }
    }

    pub(crate) fn update_timer_mins(&mut self, mins: u32) {
        self.timer_mins = mins.min(1440);
        if self.is_playing() {
            self.arm_timer_if_needed();
        }
        self.save_settings();
    }

    fn arm_timer_if_needed(&mut self) {
        if self.timer_mins > 0 {
            let secs = self.timer_mins.saturating_mul(60);
            self.timer_end_time = Some(Instant::now() + Duration::from_secs(u64::from(secs)));
            self.remaining_secs = Some(secs);
        } else {
            self.timer_end_time = None;
            self.remaining_secs = None;
        }
    }

    pub(crate) fn sync_timer_to_target_wake_time(&mut self) {
        let mins = mins_until_time(self.target_wake_hour, self.target_wake_minute);
        self.update_timer_mins(mins);
    }

    pub(crate) fn mins_until_alarm(&self) -> Option<u32> {
        self.alarm_enabled
            .then(|| mins_until_time(self.wake_hour, self.wake_minute))
    }

    pub(crate) fn formatted_remaining(&self) -> String {
        let Some(secs) = self.remaining_secs else {
            return String::new();
        };
        let h = secs / 3600;
        let m = (secs % 3600) / 60;
        let s = secs % 60;
        if h > 0 {
            format!("{h}h {m:02}m left")
        } else {
            format!("{m:02}:{s:02} left")
        }
    }

    fn cycle_bg_theme(&mut self) {
        let all = BackgroundTheme::all();
        let current_idx = all.iter().position(|&t| t == self.bg_theme).unwrap_or(0);
        self.bg_theme = all[(current_idx + 1) % all.len()];
        self.save_settings();
        self.bg_toast = Some((
            Instant::now(),
            format!("Theme: {}", self.bg_theme.short_name()),
        ));
    }

    pub(crate) fn update_eq_gain(&mut self, band: usize, gain: f32) {
        if let Some(slot) = self.eq_gains.get_mut(band) {
            let clean = sanitize_f32(gain, 0.0, 2.0, 1.0);
            *slot = clean;
            if let Some(engine) = &self.audio_engine {
                engine.params.set_eq_gain(band, clean);
            }
            self.save_settings();
        }
    }

    pub(crate) fn apply_sound_preset(&mut self, prof: Profile, lpf: f32, hpf: f32, eq: [f32; 10]) {
        self.profile = prof;
        self.lpf = sanitize_f32(lpf, 100.0, 3000.0, 300.0);
        self.hpf = sanitize_f32(hpf, 20.0, 500.0, 30.0);
        self.eq_gains = eq;
        if let Some(engine) = &self.audio_engine {
            engine.params.set_profile(prof);
            engine.params.set_lpf(self.lpf);
            engine.params.set_hpf(self.hpf);
            for (b, &g) in eq.iter().enumerate() {
                engine.params.set_eq_gain(b, g);
            }
        }
        self.save_settings();
    }

    fn tick_alarm(&mut self) {
        if !self.alarm_enabled {
            self.alarm_sounding = false;
            if self.preview_end_time.is_none() {
                if let Some(engine) = &self.audio_engine {
                    engine.params.set_wake_progress(0.0);
                }
            }
            return;
        }

        let now = ZonedDateTime::now();
        let today = now.day_of_year();
        let secs = calculate_secs_to_alarm(
            now.hour().max(0) as u8,
            now.minute().max(0) as u8,
            now.second().max(0) as u8,
            self.wake_hour,
            self.wake_minute,
        );

        if let Some(prog) = calculate_wake_progress(secs) {
            if self.alarm_dismissed_today != Some(today) {
                self.ensure_audio_engine();
                if let Some(engine) = &self.audio_engine {
                    if !engine.params.is_playing() {
                        engine.params.set_playing(true);
                    }
                    engine.params.set_wake_sound(self.wake_sound);
                    engine.params.set_wake_progress(prog);
                }
                self.alarm_sounding = true;
                return;
            }
        } else if self.alarm_dismissed_today == Some(today) && secs < -180 {
            self.alarm_dismissed_today = None;
        }

        self.alarm_sounding = false;
        if self.preview_end_time.is_none() {
            if let Some(engine) = &self.audio_engine {
                engine.params.set_wake_progress(0.0);
            }
        }
    }

    fn tick_timer(&mut self) {
        if !self.is_playing() {
            self.timer_end_time = None;
            self.remaining_secs = None;
            return;
        }
        if let Some(elapsed) = self.analytics.current_session_elapsed_seconds() {
            if let Some(engine) = &self.audio_engine {
                engine
                    .params
                    .set_session_elapsed_secs(elapsed.min(u64::from(u32::MAX)) as u32);
            }
        }
        if let Some(end_time) = self.timer_end_time {
            let tick = Instant::now();
            if tick >= end_time {
                self.timer_end_time = None;
                self.remaining_secs = None;
                self.toggle_play();
            } else {
                let rem = end_time - tick;
                let rem_secs = rem.as_secs().min(u64::from(u32::MAX)) as u32;
                self.remaining_secs = Some(rem_secs);
                let mult = if rem_secs <= 300 {
                    (rem.as_secs_f32() / 300.0).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                if let Some(engine) = &self.audio_engine {
                    engine.params.set_fade_mult(mult);
                }
            }
        }
    }
}

impl eframe::App for BrownNoiseApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        if let Some(end_time) = self.preview_end_time {
            if Instant::now() >= end_time {
                self.preview_end_time = None;
                if let Some(engine) = &self.audio_engine {
                    engine.params.set_wake_progress(0.0);
                }
            }
        }

        let now = Instant::now();
        let dt = (now - self.last_frame_instant)
            .as_secs_f32()
            .clamp(0.001, 0.1);
        self.last_frame_instant = now;

        let is_minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        let repaint_ms = if is_minimized {
            200
        } else if self.is_night_mode || self.bg_theme == BackgroundTheme::OledPitchBlack {
            66
        } else if !self.is_playing() {
            33
        } else {
            16
        };
        ctx.request_repaint_after(Duration::from_millis(repaint_ms));

        self.heartbeat_phase = (self.heartbeat_phase + 0.05 * dt) % std::f32::consts::TAU;
        self.cosmic_rotation = (self.cosmic_rotation + 0.005 * dt) % std::f32::consts::TAU;
        self.undulation_phase = (self.undulation_phase + 0.035 * dt) % std::f32::consts::TAU;
        self.breath_guide.update(dt);

        self.tick_timer();
        self.tick_alarm();

        if ctx.input(|i| i.key_pressed(egui::Key::Space)) {
            self.toggle_play();
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::B)) {
            if self.is_night_mode {
                self.is_night_mode = false;
            } else {
                self.enter_night_mode();
            }
        }

        if self.is_night_mode {
            ui::render_night_mode(self, ui);
            return;
        }

        let is_fullscreen = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
        let top_safe_inset: i8 = if is_fullscreen { 52 } else { 32 };

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .inner_margin(egui::Margin {
                        top: top_safe_inset,
                        bottom: 8,
                        left: 14,
                        right: 14,
                    })
                    .fill(self.bg_theme.base_bg()),
            )
            .show(ui, |ui| {
                let avail_w = ui.available_width();
                let avail_h = ui.available_height();
                let drawer_w = (avail_w - 20.0).max(280.0);
                let scale_factor = (avail_w / 460.0).min(avail_h / 700.0).clamp(0.82, 1.35);
                let breath_val = self.breath_guide.expansion_factor;

                ui::render_background(self, ui, avail_w, avail_h);
                ui::render_active_tab(
                    self,
                    ui,
                    drawer_w,
                    avail_w,
                    avail_h,
                    scale_factor,
                    breath_val,
                );
            });

        if ctx.input(|i| i.pointer.primary_clicked())
            && !ctx.egui_wants_pointer_input()
            && !ctx.egui_is_using_pointer()
        {
            self.cycle_bg_theme();
        }
    }
}
