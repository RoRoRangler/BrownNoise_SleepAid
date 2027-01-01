use super::{
    card_bg_main, card_frame, format_12h, format_timer_duration, mins_until_time, pill_button,
    wakeup_time_string, Tab, TimerMode, ACCENT_FILL, ACCENT_SOFT_TEXT,
};
use crate::BrownNoiseApp;
use brown_noise_core::audio::Profile;
use eframe::egui;
use jiff::ZonedDateTime;
use std::time::Duration;

const EQ_LABELS: [&str; 10] = [
    "31Hz", "62Hz", "125", "250", "500", "1k", "2k", "4k", "8k", "16k",
];

pub(crate) fn render(
    app: &mut BrownNoiseApp,
    ui: &mut egui::Ui,
    drawer_w: f32,
    avail_w: f32,
    avail_h: f32,
    scale_factor: f32,
    breath_val: f32,
) {
    ui.vertical_centered(|ui| {
        render_header(app, ui, scale_factor);
        ui.add_space(4.0);

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    render_banners(app, ui, drawer_w);
                    render_presets(app, ui, avail_w, scale_factor);
                    ui.add_space(6.0);
                    render_tone_curve(app, ui, drawer_w, scale_factor, breath_val);
                    ui.add_space(10.0);
                    render_play_button(app, ui, avail_h);
                    render_status_line(app, ui, drawer_w, scale_factor);
                    ui.add_space(6.0);
                    render_timer_card(app, ui, drawer_w);
                    ui.add_space(6.0);
                    render_volume_card(app, ui, drawer_w);
                    ui.add_space(8.0);
                });
            });
    });
}

fn render_header(app: &mut BrownNoiseApp, ui: &mut egui::Ui, scale_factor: f32) {
    ui.horizontal(|ui| {
        ui.heading(
            egui::RichText::new("BrownNoiseGenerator")
                .strong()
                .size(19.0 * scale_factor.min(1.3)),
        );

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let nav_btn = |ui: &mut egui::Ui, text: &str, tooltip: &str| {
                let btn =
                    egui::Button::new(egui::RichText::new(text).size(11.0 * scale_factor.min(1.2)))
                        .fill(egui::Color32::from_white_alpha(14))
                        .min_size(egui::vec2(
                            32.0 * scale_factor.min(1.2),
                            30.0 * scale_factor.min(1.2),
                        ))
                        .corner_radius(15);
                ui.add(btn).on_hover_text(tooltip)
            };

            if nav_btn(ui, "?", "Help, Privacy & Science").clicked() {
                app.active_tab = Tab::Help;
            }
            if nav_btn(ui, "Night", "OLED Night Mode (Esc or B)").clicked() {
                app.enter_night_mode();
            }
            if nav_btn(ui, "Tune", "Sound & Bedtime Settings").clicked() {
                app.active_tab = Tab::Settings;
            }
        });
    });
}

fn render_banners(app: &mut BrownNoiseApp, ui: &mut egui::Ui, drawer_w: f32) {
    if let Some(err) = app.audio_error.clone() {
        card_frame(
            egui::Color32::from_rgba_unmultiplied(70, 22, 28, 235),
            14,
            egui::Margin::same(8),
        )
        .show(ui, |ui| {
            ui.set_width(drawer_w - 40.0);
            ui.label(
                egui::RichText::new(format!("Audio unavailable: {err}"))
                    .size(9.5)
                    .color(egui::Color32::from_rgb(255, 190, 190)),
            );
        });
        ui.add_space(4.0);
    }

    if app.alarm_sounding {
        egui::Frame::NONE
            .fill(egui::Color32::from_rgba_unmultiplied(60, 20, 30, 240))
            .corner_radius(16)
            .stroke(egui::Stroke::new(
                1.0_f32,
                egui::Color32::from_rgb(255, 160, 180),
            ))
            .inner_margin(10)
            .show(ui, |ui| {
                ui.set_width(drawer_w - 40.0);
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Morning Wake Sound Active")
                            .strong()
                            .size(11.0)
                            .color(egui::Color32::from_rgb(255, 220, 180)),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let btn = egui::Button::new(
                            egui::RichText::new("Dismiss")
                                .size(10.0)
                                .color(egui::Color32::WHITE)
                                .strong(),
                        )
                        .fill(egui::Color32::from_rgb(190, 60, 80))
                        .corner_radius(10);
                        if ui.add(btn).clicked() {
                            app.alarm_sounding = false;
                            app.alarm_dismissed_today = Some(ZonedDateTime::now().day_of_year());
                            if let Some(engine) = &app.audio_engine {
                                engine.params.set_wake_progress(0.0);
                            }
                        }
                    });
                });
            });
        ui.add_space(4.0);
    }

    if let Some((toast_t, msg)) = &app.bg_toast {
        if toast_t.elapsed() < Duration::from_secs(3) {
            egui::Frame::NONE
                .fill(egui::Color32::from_rgba_unmultiplied(26, 14, 28, 235))
                .corner_radius(14)
                .stroke(egui::Stroke::new(
                    1.0_f32,
                    egui::Color32::from_rgb(220, 140, 170),
                ))
                .inner_margin(8)
                .show(ui, |ui| {
                    ui.set_width(drawer_w - 40.0);
                    ui.label(
                        egui::RichText::new(msg)
                            .strong()
                            .size(10.0)
                            .color(egui::Color32::from_rgb(255, 205, 220)),
                    );
                });
            ui.add_space(4.0);
        }
    }

    if app.analytics.show_survey_card {
        egui::Frame::NONE
            .fill(egui::Color32::from_rgba_unmultiplied(28, 16, 36, 240))
            .corner_radius(18)
            .stroke(egui::Stroke::new(
                1.0_f32,
                egui::Color32::from_rgb(255, 180, 140),
            ))
            .inner_margin(10)
            .show(ui, |ui| {
                ui.set_width(drawer_w - 24.0);
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("How rested do you feel?")
                            .strong()
                            .size(10.5)
                            .color(ACCENT_SOFT_TEXT),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Dismiss").clicked() {
                            app.analytics.show_survey_card = false;
                        }
                    });
                });
                ui.horizontal_wrapped(|ui| {
                    for (score, label) in [
                        (1u8, "1\nLow"),
                        (2, "2\nTired"),
                        (3, "3\nLight"),
                        (4, "4\nFair"),
                        (5, "5\nGood"),
                        (6, "6\nRested"),
                        (7, "7\nGreat"),
                    ] {
                        let btn = egui::Button::new(
                            egui::RichText::new(label)
                                .size(8.5)
                                .color(egui::Color32::WHITE),
                        )
                        .fill(ACCENT_FILL)
                        .min_size(egui::vec2(48.0, 30.0))
                        .corner_radius(12);
                        if ui.add(btn).clicked() {
                            app.analytics.log_survey_rating(score);
                            app.analytics.show_survey_card = false;
                        }
                    }
                });
            });
        ui.add_space(4.0);
    }
}

fn render_presets(app: &mut BrownNoiseApp, ui: &mut egui::Ui, avail_w: f32, scale_factor: f32) {
    ui.horizontal(|ui| {
        ui.add_space(((avail_w - (340.0 * scale_factor.min(1.2))).max(0.0)) * 0.5);
        let presets = [
            (
                Profile::Deep,
                "Deep Warmth",
                300.0,
                30.0,
                [1.8, 1.6, 1.3, 1.0, 0.7, 0.5, 0.3, 0.2, 0.1, 0.05],
                "Rich, warm brown noise that softens sharper highs.",
            ),
            (
                Profile::Ocean,
                "Ocean Swell",
                450.0,
                40.0,
                [1.5, 1.4, 1.2, 1.1, 0.9, 0.8, 0.6, 0.4, 0.3, 0.2],
                "Slow rolling swell with balanced warmth.",
            ),
            (
                Profile::Delta,
                "Low Rumble",
                250.0,
                20.0,
                [1.9, 1.7, 1.4, 1.0, 0.6, 0.4, 0.2, 0.1, 0.05, 0.02],
                "Deep, soft low-end masking sound.",
            ),
            (
                Profile::Pure,
                "Pure Natural",
                1200.0,
                30.0,
                [1.0; 10],
                "Even, full-spectrum brown-like noise.",
            ),
        ];
        for (prof, label, lpf_val, hpf_val, eq_arr, tooltip) in presets {
            let selected = app.profile == prof;
            let btn = egui::Button::new(
                egui::RichText::new(label)
                    .strong()
                    .size(10.5 * scale_factor.min(1.2)),
            )
            .fill(if selected {
                ACCENT_FILL
            } else {
                egui::Color32::from_white_alpha(15)
            })
            .corner_radius(16);
            if ui.add(btn).on_hover_text(tooltip).clicked() {
                app.apply_sound_preset(prof, lpf_val, hpf_val, eq_arr);
            }
        }
    });
}

fn render_tone_curve(
    app: &mut BrownNoiseApp,
    ui: &mut egui::Ui,
    drawer_w: f32,
    scale_factor: f32,
    breath_val: f32,
) {
    let canvas_w = drawer_w - 12.0;
    let canvas_h = (68.0 * scale_factor.min(1.2)).clamp(58.0, 80.0);
    let (response, painter) =
        ui.allocate_painter(egui::vec2(canvas_w, canvas_h), egui::Sense::drag());
    let rect = response.rect;

    painter.rect_filled(rect, 18.0, egui::Color32::from_rgb(20, 12, 24));
    painter.rect_stroke(
        rect,
        18.0,
        egui::Stroke::new(1.0_f32, egui::Color32::from_white_alpha(15)),
        egui::StrokeKind::Inside,
    );

    let zero_y = rect.center().y + 6.0;
    painter.line_segment(
        [
            egui::pos2(rect.left() + 16.0, zero_y),
            egui::pos2(rect.right() - 16.0, zero_y),
        ],
        egui::Stroke::new(1.0_f32, egui::Color32::from_white_alpha(20)),
    );

    let mut nodes = [egui::Pos2::ZERO; 10];
    for (b, slot) in nodes.iter_mut().enumerate() {
        let t = b as f32 / 9.0;
        let nx = rect.left() + 24.0 + t * (rect.width() - 48.0);
        let ny = zero_y - (app.eq_gains[b] - 1.0) * (rect.height() * 0.35);
        *slot = egui::pos2(nx, ny);
    }

    if response.dragged() || response.clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            let rel_x = pos.x - (rect.left() + 24.0);
            let band_w = ((rect.width() - 48.0) / 9.0).max(1.0);
            let closest = ((rel_x / band_w).round() as usize).clamp(0, 9);
            let new_gain = 1.0 - ((pos.y - zero_y) / (rect.height() * 0.35));
            app.update_eq_gain(closest, new_gain);
        }
    }

    let mut spline = Vec::with_capacity(130);
    for i in 0..9usize {
        let (p0, p1, p2, p3) = (
            nodes[i.saturating_sub(1)],
            nodes[i],
            nodes[i + 1],
            nodes[(i + 2).min(9)],
        );
        for step in 0..14 {
            let t = step as f32 / 14.0;
            let t2 = t * t;
            let t3 = t2 * t;
            let x = 0.5
                * ((2.0 * p1.x)
                    + (-p0.x + p2.x) * t
                    + (2.0 * p0.x - 5.0 * p1.x + 4.0 * p2.x - p3.x) * t2
                    + (-p0.x + 3.0 * p1.x - 3.0 * p2.x + p3.x) * t3);
            let mut y = 0.5
                * ((2.0 * p1.y)
                    + (-p0.y + p2.y) * t
                    + (2.0 * p0.y - 5.0 * p1.y + 4.0 * p2.y - p3.y) * t2
                    + (-p0.y + 3.0 * p1.y - 3.0 * p2.y + p3.y) * t3);
            if app.is_playing() {
                y += ((t * std::f32::consts::PI + app.heartbeat_phase).sin()) * (1.2 * breath_val);
            }
            spline.push(egui::pos2(x, y));
        }
    }
    spline.push(nodes[9]);

    for window in spline.windows(2) {
        painter.line_segment(
            [window[0], window[1]],
            egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(195, 95, 80)),
        );
    }

    painter.text(
        egui::pos2(rect.right() - 14.0, rect.top() + 8.0),
        egui::Align2::RIGHT_TOP,
        if app.is_playing() {
            "TONE CURVE • PLAYING"
        } else {
            "TONE CURVE • STANDBY"
        },
        egui::FontId::monospace(8.5 * scale_factor.min(1.2)),
        egui::Color32::from_rgb(210, 130, 95),
    );

    for (b, &pt) in nodes.iter().enumerate() {
        let color = if app.eq_gains[b] > 1.05 {
            egui::Color32::from_rgb(215, 125, 75)
        } else if app.eq_gains[b] < 0.95 {
            egui::Color32::from_rgb(150, 70, 125)
        } else {
            egui::Color32::from_rgb(175, 65, 55)
        };
        painter.circle_filled(pt, 5.5, color);
        painter.circle_filled(pt, 2.2, egui::Color32::WHITE);
        painter.text(
            egui::pos2(pt.x, rect.bottom() - 5.0),
            egui::Align2::CENTER_BOTTOM,
            EQ_LABELS[b],
            egui::FontId::proportional(7.5 * scale_factor.min(1.2)),
            egui::Color32::from_white_alpha(90),
        );
    }
}

fn render_play_button(app: &mut BrownNoiseApp, ui: &mut egui::Ui, avail_h: f32) {
    let diameter = (avail_h * 0.14).clamp(84.0, 104.0);
    let playing = app.is_playing();
    let (res, painter) = ui.allocate_painter(
        egui::vec2(diameter + 20.0, diameter + 20.0),
        egui::Sense::click(),
    );
    let center = res.rect.center();

    if playing {
        painter.circle_filled(
            center,
            diameter * 0.5 + 6.0,
            egui::Color32::from_rgba_unmultiplied(165, 55, 65, 24),
        );
    }

    let fill = if playing {
        egui::Color32::from_rgba_unmultiplied(120, 45, 55, 55)
    } else {
        egui::Color32::from_rgba_unmultiplied(25, 18, 35, 45)
    };
    painter.circle_filled(center, diameter * 0.5, fill);
    painter.circle_stroke(
        center,
        diameter * 0.5,
        egui::Stroke::new(1.0_f32, egui::Color32::from_white_alpha(30)),
    );

    let icon_y = center.y - diameter * 0.08;
    let scale = (diameter / 120.0).clamp(0.8, 1.8);
    if playing {
        let bar_w = 5.0 * scale;
        let bar_h = 16.0 * scale;
        let gap = 4.0 * scale;
        for sign in [-1.0_f32, 1.0_f32] {
            painter.rect_filled(
                egui::Rect::from_center_size(
                    egui::pos2(center.x + sign * gap, icon_y),
                    egui::vec2(bar_w, bar_h),
                ),
                2.5,
                egui::Color32::from_white_alpha(190),
            );
        }
    } else {
        let size = 9.0 * scale;
        let tri = egui::epaint::PathShape::convex_polygon(
            vec![
                egui::pos2(center.x - size * 0.7 + 2.0, icon_y - size),
                egui::pos2(center.x - size * 0.7 + 2.0, icon_y + size),
                egui::pos2(center.x + size * 1.1 + 2.0, icon_y),
            ],
            egui::Color32::from_white_alpha(190),
            egui::Stroke::NONE,
        );
        painter.add(tri);
    }

    painter.text(
        egui::pos2(center.x, center.y + diameter * 0.14),
        egui::Align2::CENTER_CENTER,
        if playing { "STOP" } else { "SLEEP" },
        egui::FontId::proportional((12.0 * scale).clamp(10.0, 20.0)),
        egui::Color32::from_white_alpha(190),
    );
    let res = res.on_hover_text(
        "Click or press Space to play/stop. Tip: turn on macOS Focus (Sleep / Do Not Disturb) \
         or system Do Not Disturb until wake time so notifications do not chime overnight.",
    );
    if res.clicked() {
        app.toggle_play();
    }
}

fn render_status_line(app: &BrownNoiseApp, ui: &mut egui::Ui, drawer_w: f32, scale_factor: f32) {
    ui.allocate_ui_with_layout(
        egui::vec2(drawer_w, 22.0),
        egui::Layout::top_down(egui::Align::Center),
        |ui| {
            if app.remaining_secs.is_some() && app.is_playing() {
                ui.label(
                    egui::RichText::new(app.formatted_remaining())
                        .color(egui::Color32::from_rgb(240, 185, 170))
                        .size(11.0 * scale_factor.min(1.2))
                        .strong(),
                );
            } else if app.is_playing() {
                ui.label(
                    egui::RichText::new("Playing continuously")
                        .color(egui::Color32::from_white_alpha(120))
                        .size(10.0),
                );
            } else {
                ui.label(
                    egui::RichText::new("Ready")
                        .color(egui::Color32::from_white_alpha(80))
                        .size(10.0),
                );
            }
        },
    );
}

const NO_STOP_SLIDER_VAL: u32 = 735;

fn render_timer_card(app: &mut BrownNoiseApp, ui: &mut egui::Ui, drawer_w: f32) {
    card_frame(card_bg_main(), 20, egui::Margin::symmetric(14, 8)).show(ui, |ui| {
        ui.set_width(drawer_w - 24.0);
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                let is_dur = app.timer_mode == TimerMode::Duration;
                if pill_button(ui, "Duration", is_dur, 9.0, None, 10)
                    .on_hover_text("Play for a set duration, or drag all the way right for No Stop.")
                    .clicked()
                {
                    app.timer_mode = TimerMode::Duration;
                }
                if pill_button(ui, "Wake Up At...", !is_dur, 9.0, None, 10)
                    .on_hover_text(
                        "Automatically calculates hours until your chosen wake time. Pair with \
                         system Focus / Do Not Disturb until that time to silence overnight alerts.",
                    )
                    .clicked()
                {
                    app.timer_mode = TimerMode::WakeAtTime;
                    app.sync_timer_to_target_wake_time();
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let summary = if is_dur {
                        if app.timer_mins > 0 {
                            format!(
                                "{} • Stops at {}",
                                format_timer_duration(app.timer_mins),
                                wakeup_time_string(app.timer_mins)
                            )
                        } else {
                            "No stop • Plays continuously".to_string()
                        }
                    } else {
                        let mins = mins_until_time(app.target_wake_hour, app.target_wake_minute);
                        format!(
                            "Plays {}h {}m until {}",
                            mins / 60,
                            mins % 60,
                            format_12h(app.target_wake_hour, app.target_wake_minute)
                        )
                    };
                    ui.label(
                        egui::RichText::new(summary)
                            .color(egui::Color32::from_rgb(255, 190, 140))
                            .size(9.5),
                    );
                });
            });

            ui.add_space(4.0);
            match app.timer_mode {
                TimerMode::Duration => {
                    ui.style_mut().spacing.slider_width = (drawer_w - 52.0).max(100.0);
                    // Map `timer_mins == 0` (continuous) to the rightmost notch above 12h (720m).
                    let mut slider_val = if app.timer_mins == 0 {
                        NO_STOP_SLIDER_VAL
                    } else {
                        app.timer_mins.clamp(15, 720)
                    };
                    if ui
                        .add(
                            egui::Slider::new(&mut slider_val, 15..=NO_STOP_SLIDER_VAL)
                                .step_by(15.0)
                                .show_value(false),
                        )
                        .changed()
                    {
                        let new_mins = if slider_val >= NO_STOP_SLIDER_VAL {
                            0
                        } else {
                            slider_val
                        };
                        app.update_timer_mins(new_mins);
                    }

                    ui.add_space(3.0);
                    ui.horizontal(|ui| {
                        for (mins, label) in
                            [(360u32, "6h"), (450, "7.5h"), (540, "9h"), (0, "No Stop")]
                        {
                            if pill_button(ui, label, app.timer_mins == mins, 9.0, None, 10)
                                .clicked()
                            {
                                app.update_timer_mins(mins);
                            }
                        }

                        if let Some(alarm_mins) = app.mins_until_alarm() {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let text = format!(
                                        "Match Alarm ({}h {}m)",
                                        alarm_mins / 60,
                                        alarm_mins % 60
                                    );
                                    if pill_button(ui, &text, false, 9.0, None, 10).clicked() {
                                        app.update_timer_mins(alarm_mins);
                                    }
                                },
                            );
                        }
                    });
                }
                TimerMode::WakeAtTime => {
                    ui.horizontal(|ui| {
                        ui.style_mut().spacing.slider_width =
                            ((drawer_w - 190.0) * 0.5).clamp(48.0, 90.0);
                        let mut hr = app.target_wake_hour;
                        if ui
                            .add(egui::Slider::new(&mut hr, 0..=23).show_value(false))
                            .changed()
                        {
                            app.target_wake_hour = hr;
                            app.sync_timer_to_target_wake_time();
                        }
                        let mut min = app.target_wake_minute;
                        if ui
                            .add(egui::Slider::new(&mut min, 0..=59).step_by(5.0).suffix("m"))
                            .changed()
                        {
                            app.target_wake_minute = min;
                            app.sync_timer_to_target_wake_time();
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            for (ph, pm, lbl) in [
                                (8u8, 0u8, "8am"),
                                (7, 30, "7:30"),
                                (7, 0, "7am"),
                                (6, 30, "6:30"),
                            ] {
                                let sel =
                                    app.target_wake_hour == ph && app.target_wake_minute == pm;
                                if pill_button(ui, lbl, sel, 8.5, None, 8).clicked() {
                                    app.target_wake_hour = ph;
                                    app.target_wake_minute = pm;
                                    app.sync_timer_to_target_wake_time();
                                }
                            }
                        });
                    });
                }
            }
        });
    });
}

fn render_volume_card(app: &mut BrownNoiseApp, ui: &mut egui::Ui, drawer_w: f32) {
    card_frame(card_bg_main(), 20, egui::Margin::symmetric(14, 8)).show(ui, |ui| {
        ui.set_width(drawer_w - 24.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Volume").size(10.5));
            ui.add_space(4.0);
            ui.style_mut().spacing.slider_width = (drawer_w - 170.0).max(80.0);
            if ui
                .add(egui::Slider::new(&mut app.volume, 0.0..=1.0).show_value(false))
                .changed()
            {
                if let Some(engine) = &app.audio_engine {
                    engine.params.set_volume(app.volume);
                }
                app.save_settings();
            }
            ui.label(
                egui::RichText::new(format!("{:.0}%", app.volume * 100.0))
                    .size(10.0)
                    .color(egui::Color32::from_white_alpha(170)),
            );
        });
    });
}
