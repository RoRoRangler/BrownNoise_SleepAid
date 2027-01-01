mod help_tab;
mod main_tab;
mod night_mode;
mod settings_tab;

use crate::BrownNoiseApp;
use brown_noise_core::sleep_analytics::calculate_mins_until_time;
use eframe::egui;
use jiff::{SignedDuration, ZonedDateTime};

pub(crate) const ACCENT_FILL: egui::Color32 = egui::Color32::from_rgb(180, 75, 95);
pub(crate) const ACCENT_SOFT_TEXT: egui::Color32 = egui::Color32::from_rgb(255, 200, 160);
pub(crate) fn card_bg() -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(20, 12, 28, 195)
}
pub(crate) fn card_bg_main() -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(20, 12, 28, 55)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BackgroundTheme {
    NocturnalIndigoEmber,
    SunsetTwilight,
    DeepAmberEmber,
    ObservableUniverse,
    TranslucentDesktopGlass,
    NocturnalSage,
    OledPitchBlack,
}

impl BackgroundTheme {
    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::NocturnalIndigoEmber => "Midnight Indigo (Default)",
            Self::SunsetTwilight => "Sunset Twilight Plum",
            Self::DeepAmberEmber => "Deep Amber Campfire",
            Self::ObservableUniverse => "Celestial Deep Space",
            Self::TranslucentDesktopGlass => "Translucent Glass",
            Self::NocturnalSage => "Nocturnal Sage",
            Self::OledPitchBlack => "Pure OLED True Black",
        }
    }

    pub(crate) fn short_name(self) -> &'static str {
        match self {
            Self::NocturnalIndigoEmber => "Midnight Indigo",
            Self::SunsetTwilight => "Sunset Twilight Plum",
            Self::DeepAmberEmber => "Deep Amber Campfire",
            Self::ObservableUniverse => "Celestial Deep Space",
            Self::TranslucentDesktopGlass => "Translucent Glass",
            Self::NocturnalSage => "Nocturnal Sage",
            Self::OledPitchBlack => "Pure OLED True Black",
        }
    }

    pub(crate) fn base_bg(self) -> egui::Color32 {
        match self {
            Self::NocturnalIndigoEmber => egui::Color32::from_rgb(8, 5, 18),
            Self::SunsetTwilight => egui::Color32::from_rgb(18, 8, 16),
            Self::DeepAmberEmber => egui::Color32::from_rgb(16, 8, 6),
            Self::NocturnalSage => egui::Color32::from_rgb(6, 16, 10),
            Self::ObservableUniverse => egui::Color32::from_rgb(5, 4, 14),
            Self::TranslucentDesktopGlass => egui::Color32::from_rgba_unmultiplied(8, 5, 16, 65),
            Self::OledPitchBlack => egui::Color32::BLACK,
        }
    }

    pub(crate) fn glow_rgb(self) -> (u8, u8, u8) {
        match self {
            Self::NocturnalIndigoEmber => (45, 28, 70),
            Self::SunsetTwilight => (65, 25, 50),
            Self::DeepAmberEmber => (75, 35, 18),
            Self::NocturnalSage => (22, 55, 38),
            Self::ObservableUniverse => (50, 30, 75),
            Self::TranslucentDesktopGlass => (55, 30, 45),
            Self::OledPitchBlack => (0, 0, 0),
        }
    }

    pub(crate) fn from_u8(val: u8) -> Self {
        match val {
            1 => Self::SunsetTwilight,
            2 => Self::DeepAmberEmber,
            3 => Self::ObservableUniverse,
            4 => Self::TranslucentDesktopGlass,
            5 => Self::NocturnalSage,
            6 => Self::OledPitchBlack,
            _ => Self::NocturnalIndigoEmber,
        }
    }

    pub(crate) fn to_u8(self) -> u8 {
        match self {
            Self::NocturnalIndigoEmber => 0,
            Self::SunsetTwilight => 1,
            Self::DeepAmberEmber => 2,
            Self::ObservableUniverse => 3,
            Self::TranslucentDesktopGlass => 4,
            Self::NocturnalSage => 5,
            Self::OledPitchBlack => 6,
        }
    }

    pub(crate) fn all() -> [Self; 7] {
        [
            Self::NocturnalIndigoEmber,
            Self::SunsetTwilight,
            Self::DeepAmberEmber,
            Self::ObservableUniverse,
            Self::TranslucentDesktopGlass,
            Self::NocturnalSage,
            Self::OledPitchBlack,
        ]
    }
}

pub(crate) struct CosmicStar {
    pub(crate) dist: f32,
    pub(crate) base_angle: f32,
    pub(crate) brightness: f32,
    pub(crate) size: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TimerMode {
    Duration,
    WakeAtTime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tab {
    Main,
    Settings,
    Help,
}

pub(crate) fn format_timer_duration(mins: u32) -> String {
    if mins == 0 {
        return "No Stop".to_string();
    }
    let h = mins / 60;
    let m = mins % 60;
    if h > 0 && m > 0 {
        format!("{h}h {m}m")
    } else if h > 0 {
        format!("{h}h")
    } else {
        format!("{m}m")
    }
}

pub(crate) fn format_12h(hour: u8, minute: u8) -> String {
    let h = hour.min(23);
    let m = minute.min(59);
    let am_pm = if h >= 12 { "PM" } else { "AM" };
    let display_h = match h {
        0 => 12,
        13..=23 => h - 12,
        other => other,
    };
    format!("{display_h}:{m:02} {am_pm}")
}

pub(crate) fn mins_until_time(hour: u8, minute: u8) -> u32 {
    let now = ZonedDateTime::now();
    calculate_mins_until_time(
        now.hour().max(0) as u8,
        now.minute().max(0) as u8,
        hour,
        minute,
    )
}

pub(crate) fn wakeup_time_string(timer_mins: u32) -> String {
    if timer_mins == 0 {
        return "No Stop".to_string();
    }
    let now = ZonedDateTime::now();
    let target = now
        .checked_add(SignedDuration::from_mins(i64::from(timer_mins)))
        .unwrap_or(now);
    format_12h(target.hour().max(0) as u8, target.minute().max(0) as u8)
}

pub(crate) fn card_frame(fill: egui::Color32, radius: u8, margin: egui::Margin) -> egui::Frame {
    egui::Frame::NONE
        .fill(fill)
        .corner_radius(radius)
        .inner_margin(margin)
}

pub(crate) fn pill_button(
    ui: &mut egui::Ui,
    label: &str,
    selected: bool,
    size: f32,
    min_size: Option<egui::Vec2>,
    radius: u8,
) -> egui::Response {
    let text_color = if selected {
        egui::Color32::WHITE
    } else {
        egui::Color32::from_white_alpha(180)
    };
    let fill = if selected {
        ACCENT_FILL
    } else {
        egui::Color32::from_white_alpha(12)
    };
    let mut btn = egui::Button::new(egui::RichText::new(label).size(size).color(text_color))
        .fill(fill)
        .corner_radius(radius);
    if let Some(ms) = min_size {
        btn = btn.min_size(ms);
    }
    ui.add(btn)
}

pub(crate) fn render_background(app: &BrownNoiseApp, ui: &egui::Ui, avail_w: f32, avail_h: f32) {
    if app.bg_theme == BackgroundTheme::OledPitchBlack {
        return;
    }
    let screen_rect = ui.max_rect();
    let center = screen_rect.center();
    let painter = ui.painter();
    let (wr, wg, wb) = app.bg_theme.glow_rgb();
    let halo_r = (avail_w.min(avail_h) * 0.45).max(120.0);
    for step in 0..4u8 {
        let r = halo_r * (f32::from(4 - step) / 4.0);
        painter.circle_filled(
            center,
            r,
            egui::Color32::from_rgba_unmultiplied(wr, wg, wb, (step + 1) * 3),
        );
    }
    for (idx, star) in app.cosmic_stars.iter().enumerate() {
        let angle = star.base_angle + app.cosmic_rotation * 0.2;
        let r = (star.dist * 0.95).min(avail_w * 0.48);
        let pos = egui::pos2(center.x + angle.cos() * r, center.y + angle.sin() * r);
        if screen_rect.contains(pos) {
            let twinkle = 0.6 + 0.4 * (app.undulation_phase * 1.2 + idx as f32 * 0.5).sin();
            let alpha = (14.0 * star.brightness * twinkle) as u8;
            painter.circle_filled(
                pos,
                (star.size * 0.8).clamp(0.8, 1.6),
                egui::Color32::from_rgba_unmultiplied(200, 190, 225, alpha),
            );
        }
    }
}

pub(crate) fn render_subpage_header(
    app: &mut BrownNoiseApp,
    ui: &mut egui::Ui,
    title: &str,
    scale_factor: f32,
) {
    ui.horizontal(|ui| {
        let back_btn = egui::Button::new(
            egui::RichText::new("Back")
                .strong()
                .size(11.0)
                .color(egui::Color32::WHITE),
        )
        .fill(egui::Color32::from_white_alpha(20))
        .corner_radius(14);
        if ui.add(back_btn).clicked() {
            app.active_tab = Tab::Main;
        }

        ui.add_space(6.0);
        ui.heading(
            egui::RichText::new(title)
                .strong()
                .size(14.0 * scale_factor.min(1.2)),
        );

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let night_btn = egui::Button::new(egui::RichText::new("Night").size(10.0))
                .fill(egui::Color32::from_white_alpha(14))
                .min_size(egui::vec2(46.0, 26.0))
                .corner_radius(13);
            if ui
                .add(night_btn)
                .on_hover_text("Dimmed OLED clock screen (Esc or B)")
                .clicked()
            {
                app.enter_night_mode();
            }
        });
    });
}

pub(crate) fn render_mini_player_bar(app: &mut BrownNoiseApp, ui: &mut egui::Ui, drawer_w: f32) {
    egui::Frame::NONE
        .fill(egui::Color32::from_rgba_unmultiplied(16, 10, 24, 245))
        .corner_radius(20)
        .stroke(egui::Stroke::new(
            1.0_f32,
            egui::Color32::from_white_alpha(20),
        ))
        .inner_margin(egui::Margin::symmetric(14, 8))
        .show(ui, |ui| {
            ui.set_width(drawer_w);
            ui.horizontal(|ui| {
                let playing = app.is_playing();
                let play_btn = egui::Button::new(
                    egui::RichText::new(if playing { "Stop" } else { "Play" })
                        .strong()
                        .size(11.0)
                        .color(egui::Color32::WHITE),
                )
                .fill(if playing {
                    egui::Color32::from_rgb(190, 60, 80)
                } else {
                    egui::Color32::from_rgb(60, 140, 90)
                })
                .corner_radius(14);
                if ui.add(play_btn).clicked() {
                    app.toggle_play();
                }

                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(app.profile.title())
                        .size(10.0)
                        .color(egui::Color32::from_rgb(255, 180, 140)),
                );

                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new("Vol")
                        .size(9.5)
                        .color(egui::Color32::from_white_alpha(160)),
                );
                ui.style_mut().spacing.slider_width = (drawer_w - 240.0).clamp(60.0, 130.0);
                if ui
                    .add(egui::Slider::new(&mut app.volume, 0.0..=1.0).show_value(false))
                    .changed()
                {
                    if let Some(engine) = &app.audio_engine {
                        engine.params.set_volume(app.volume);
                    }
                    app.save_settings();
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let done_btn = egui::Button::new(
                        egui::RichText::new("Done")
                            .strong()
                            .size(11.0)
                            .color(egui::Color32::WHITE),
                    )
                    .fill(ACCENT_FILL)
                    .corner_radius(14);
                    if ui.add(done_btn).clicked() {
                        app.active_tab = Tab::Main;
                    }
                });
            });
        });
}

pub(crate) fn render_active_tab(
    app: &mut BrownNoiseApp,
    ui: &mut egui::Ui,
    drawer_w: f32,
    avail_w: f32,
    avail_h: f32,
    scale_factor: f32,
    breath_val: f32,
) {
    match app.active_tab {
        Tab::Main => main_tab::render(
            app,
            ui,
            drawer_w,
            avail_w,
            avail_h,
            scale_factor,
            breath_val,
        ),
        Tab::Settings => settings_tab::render(app, ui, drawer_w, avail_h, scale_factor),
        Tab::Help => help_tab::render(app, ui, drawer_w, avail_h, scale_factor),
    }
}

pub(crate) fn render_night_mode(app: &mut BrownNoiseApp, ui: &mut egui::Ui) {
    night_mode::render(app, ui);
}
