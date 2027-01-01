use super::format_12h;
use crate::BrownNoiseApp;
use eframe::egui;
use jiff::ZonedDateTime;
use std::time::Duration;

pub(crate) fn render(app: &mut BrownNoiseApp, ui: &mut egui::Ui) {
    let is_armed = app.night_mode_entered_at.elapsed() >= Duration::from_millis(1500);
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(egui::Color32::BLACK))
        .show(ui, |ui| {
            let response = ui.allocate_response(ui.available_size(), egui::Sense::click());
            if is_armed {
                let has_click = response.clicked() || ui.input(|i| i.pointer.any_click());
                let has_key = ui.input(|i| !i.keys_down.is_empty());
                let has_motion = ui.input(|i| i.pointer.motion().is_some_and(|m| m.length() > 6.0));
                if has_click || has_key || has_motion {
                    app.is_night_mode = false;
                    if app.alarm_sounding {
                        app.alarm_sounding = false;
                        app.alarm_dismissed_today = Some(ZonedDateTime::now().day_of_year());
                        if let Some(engine) = &app.audio_engine {
                            engine.params.set_wake_progress(0.0);
                        }
                    }
                }
            }

            let now = ZonedDateTime::now();
            let clock_str = format_12h(now.hour().max(0) as u8, now.minute().max(0) as u8);
            let breath_alpha =
                (25.0 + 35.0 * (0.5 + 0.5 * (app.heartbeat_phase * 2.0).sin())) as u8;

            ui.vertical_centered(|ui| {
                ui.add_space(ui.available_height() * 0.34);
                ui.label(
                    egui::RichText::new(clock_str)
                        .font(egui::FontId::proportional(50.0))
                        .color(egui::Color32::from_white_alpha(breath_alpha)),
                );
                ui.add_space(10.0);
                if app.remaining_secs.is_some() {
                    ui.label(
                        egui::RichText::new(app.formatted_remaining())
                            .color(egui::Color32::from_rgba_unmultiplied(
                                255,
                                180,
                                160,
                                breath_alpha,
                            ))
                            .size(14.0),
                    );
                } else {
                    ui.label(
                        egui::RichText::new(if app.is_playing() {
                            "Playing continuously"
                        } else {
                            "Silent"
                        })
                        .color(egui::Color32::from_white_alpha(45))
                        .size(12.0),
                    );
                }
                if app.alarm_sounding {
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new("Morning wake sound active — tap to dismiss")
                            .color(egui::Color32::from_rgb(255, 215, 120))
                            .size(14.0),
                    );
                }
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new(if is_armed {
                        "Click or press any key to wake"
                    } else {
                        "Night mode arming..."
                    })
                    .color(egui::Color32::from_white_alpha(35))
                    .size(10.0),
                );
            });
        });
}
