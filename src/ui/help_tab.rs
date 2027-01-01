use super::{
    card_frame, format_12h, pill_button, render_mini_player_bar, render_subpage_header, Tab,
    ACCENT_SOFT_TEXT,
};
use crate::BrownNoiseApp;
use brown_noise_core::sleep_analytics::{AnalyticsPeriod, SleepAnalyticsTracker};
use eframe::egui;

pub(crate) fn render(
    app: &mut BrownNoiseApp,
    ui: &mut egui::Ui,
    drawer_w: f32,
    avail_h: f32,
    scale_factor: f32,
) {
    render_subpage_header(app, ui, "Help, Privacy & Science", scale_factor);
    ui.add_space(6.0);

    let scroll_h = (avail_h - 105.0).max(180.0);
    egui::ScrollArea::vertical()
        .max_height(scroll_h)
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
        .show(ui, |ui| {
            card_frame(
                egui::Color32::from_rgba_unmultiplied(18, 10, 24, 235),
                18,
                egui::Margin::same(14),
            )
            .show(ui, |ui| {
                ui.set_width((drawer_w - 48.0).max(240.0));

                egui::CollapsingHeader::new(
                    egui::RichText::new("Quick Guide & Shortcuts")
                        .strong()
                        .size(11.0)
                        .color(ACCENT_SOFT_TEXT),
                )
                .default_open(true)
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(
                            "• Spacebar: Play or stop sound.\n\
                             • Esc or B: Toggle the dimmed OLED bedside clock.\n\
                             • Drag the tone curve: Shape low-to-high EQ balance.\n\
                             • Sleep Timer: Choose a duration (6h, 7.5h, 9h, or slider), slide all the way right for No Stop, or pick an exact wake-up time.\n\
                             • Silence system chimes: Turn on macOS Focus → Sleep / Do Not Disturb (until your wake time) or Linux Do Not Disturb so OS alerts, emails, and chimes cannot wake you while sound is playing. This app never asks for OS automation permissions to change system settings for you.\n\
                             • Listening hygiene: Actual loudness depends on your speakers or headphones and system volume. Keep volume comfortable.",
                        )
                        .size(9.5),
                    );
                });

                ui.add_space(6.0);
                egui::CollapsingHeader::new(
                    egui::RichText::new("Privacy, Security & Formal Verification")
                        .strong()
                        .size(11.0)
                        .color(egui::Color32::from_rgb(140, 255, 180)),
                )
                .default_open(false)
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "BrownNoiseGenerator v{} is MIT-licensed open-source software built in safe Rust:",
                            env!("CARGO_PKG_VERSION")
                        ))
                        .size(9.5),
                    );
                    ui.label(
                        egui::RichText::new(
                            "• Zero unsafe code: #![forbid(unsafe_code)] enforced on both library and app crates.\n\
                             • Zero network, shell, or microphone code: All sound is generated locally in memory; no telemetry or auto-updater.\n\
                             • Lock-free, bounded DSP: Real-time audio callback allocates no heap memory, holds no locks, sanitizes NaN/Inf inputs, and limits output strictly within ±0.95 full scale.\n\
                             • Atomic private storage: Local JSON files are read with symlink/size checks and written atomically with owner-only permissions (0600 on Unix).\n\
                             • Verifiable invariants: 9 Kani symbolic proofs verified in CI, deterministic fuzz tests, and static containment tests ship in the repository.",
                        )
                        .size(9.5),
                    );
                });

                ui.add_space(6.0);
                render_sessions_section(app, ui);

                ui.add_space(6.0);
                egui::CollapsingHeader::new(
                    egui::RichText::new("Plain-English Sound Glossary")
                        .strong()
                        .size(11.0)
                        .color(ACCENT_SOFT_TEXT),
                )
                .default_open(false)
                .show(ui, |ui| {
                    for (term, def) in [
                        (
                            "Brown-like noise",
                            "Smooth, low-heavy noise generated locally from math. No audio loop is played.",
                        ),
                        (
                            "Soothing warmth (LPF)",
                            "Gently softens sharper high frequencies (100–3000 Hz).",
                        ),
                        (
                            "Deep bass level (HPF)",
                            "Reduces very low rumble (20–500 Hz) so small speakers stay clear.",
                        ),
                        (
                            "10-band tone curve",
                            "Adjustable gain from 31.25 Hz to 16 kHz. Presets are sound-design choices, not room calibrations.",
                        ),
                        (
                            "Optional sleep tones",
                            "Gentle beat frequencies (1.5, 5, 7.83, or 10 Hz) as stereo tones or pulsed speaker tones.",
                        ),
                        (
                            "Breathing timing",
                            "Fixed guides (11s = ~5.45/min; 4-7-8 = 19s; Box = 16s). Nothing is measured.",
                        ),
                    ] {
                        ui.label(
                            egui::RichText::new(format!("{term}:"))
                                .strong()
                                .size(9.5)
                                .color(egui::Color32::from_rgb(255, 180, 140)),
                        );
                        ui.label(egui::RichText::new(def).size(9.0));
                    }
                });

                ui.add_space(6.0);
                egui::CollapsingHeader::new(
                    egui::RichText::new("Scientific Sources & Limits")
                        .strong()
                        .size(11.0)
                        .color(egui::Color32::from_rgb(170, 215, 255)),
                )
                .default_open(false)
                .show(ui, brown_noise_core::science::show);

                ui.add_space(6.0);
                egui::CollapsingHeader::new(
                    egui::RichText::new("Offline Updates & Verification")
                        .strong()
                        .size(11.0)
                        .color(ACCENT_SOFT_TEXT),
                )
                .default_open(false)
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(
                            "This app intentionally contains no auto-updater, remote patching, or network client.\n\n\
                             To update safely:\n\
                             1. Download the release artifact from GitHub Releases.\n\
                             2. Verify its checksum against SHA256SUMS.txt.\n\
                             3. Or rebuild locally with: cargo build --release --locked",
                        )
                        .size(9.5),
                    );
                });
            });
        });

    ui.add_space(4.0);
    render_mini_player_bar(app, ui, drawer_w);
}

fn render_sessions_section(app: &mut BrownNoiseApp, ui: &mut egui::Ui) {
    egui::CollapsingHeader::new(
        egui::RichText::new("App Sessions & Self-Reported Ratings")
            .strong()
            .size(11.0)
            .color(ACCENT_SOFT_TEXT),
    )
    .default_open(false)
    .show(ui, |ui| {
        ui.label(
            egui::RichText::new(
                "These entries record app usage and your own ratings—not measured sleep.",
            )
            .size(9.0)
            .color(egui::Color32::from_white_alpha(180)),
        );
        let legacy_count = app.analytics.legacy_session_count();
        if legacy_count > 0 {
            ui.label(
                egui::RichText::new(format!(
                    "{legacy_count} older records have unknown provenance and are excluded from summaries."
                ))
                .size(9.0),
            );
        }

        ui.horizontal_wrapped(|ui| {
            for p in [
                AnalyticsPeriod::Week,
                AnalyticsPeriod::Month,
                AnalyticsPeriod::Quarter,
                AnalyticsPeriod::Year,
                AnalyticsPeriod::AllTime,
            ] {
                if pill_button(
                    ui,
                    p.title(),
                    app.analytics.selected_period == p,
                    9.0,
                    None,
                    10,
                )
                .clicked()
                {
                    app.analytics.selected_period = p;
                }
            }
        });

        let period = app.analytics.selected_period;
        let count = app
            .analytics
            .filtered_sessions(period)
            .iter()
            .filter(|s| s.duration_minutes > 0)
            .count();
        let total_hrs = app.analytics.total_restful_hours(period);
        let avg_hrs = app.analytics.average_session_hours(period);
        let (bed_h, bed_m) =
            SleepAnalyticsTracker::calculate_ideal_bedtime(app.wake_hour, app.wake_minute, 5);

        if let Some(rating) = app.analytics.average_rating(period) {
            ui.label(
                egui::RichText::new(format!("Average rating: {rating:.1} / 7.0"))
                    .size(9.5)
                    .color(egui::Color32::from_rgb(255, 220, 120)),
            );
        }
        ui.label(
            egui::RichText::new(format!(
                "Sessions ({}): {count} • Total: {total_hrs:.1} hrs • Avg: {avg_hrs:.1} hrs",
                period.title()
            ))
            .size(9.5),
        );
        ui.label(
            egui::RichText::new(format!(
                "Fixed bedtime estimate for {} wake: {} (7.5h + 15m)",
                format_12h(app.wake_hour, app.wake_minute),
                format_12h(bed_h, bed_m)
            ))
            .size(9.0)
            .color(egui::Color32::from_rgb(180, 220, 255)),
        );
        for line in app.analytics.recent_sessions_summary() {
            ui.label(
                egui::RichText::new(line)
                    .size(9.0)
                    .color(egui::Color32::from_white_alpha(170)),
            );
        }
        if ui.button("Log Morning Rating").clicked() {
            app.analytics.show_survey_card = true;
            app.active_tab = Tab::Main;
        }
    });
}
