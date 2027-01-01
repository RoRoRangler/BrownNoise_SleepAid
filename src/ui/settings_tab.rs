use super::{
    card_bg, card_frame, format_12h, pill_button, render_mini_player_bar, render_subpage_header,
    BackgroundTheme, ACCENT_SOFT_TEXT,
};
use crate::BrownNoiseApp;
use brown_noise_core::audio::WakeSoundscape;
use brown_noise_core::binaural::{AcousticDeliveryMode, BrainwaveBand};
use brown_noise_core::breath_guide::BreathingTechnique;
use brown_noise_core::eq_presets::AcousticTargetProfile;
use brown_noise_core::nature::NatureSoundscape;
use eframe::egui;
use std::time::{Duration, Instant};

pub(crate) fn render(
    app: &mut BrownNoiseApp,
    ui: &mut egui::Ui,
    drawer_w: f32,
    avail_h: f32,
    scale_factor: f32,
) {
    render_subpage_header(app, ui, "Sound & Bedtime Settings", scale_factor);
    ui.add_space(6.0);

    let scroll_h = (avail_h - 105.0).max(180.0);
    egui::ScrollArea::vertical()
        .max_height(scroll_h)
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
        .show(ui, |ui| {
            let content_w = (drawer_w - 48.0).max(240.0);
            ui.set_width(content_w);
            ui.style_mut().spacing.slider_width = (content_w - 180.0).max(80.0);
            let btn_half_w = ((content_w - 10.0) * 0.5).max(110.0);

            render_sound_card(app, ui, btn_half_w);
            ui.add_space(8.0);
            render_routine_card(app, ui, btn_half_w);
            ui.add_space(8.0);
            render_theme_card(app, ui, btn_half_w);
        });

    ui.add_space(4.0);
    render_mini_player_bar(app, ui, drawer_w);
}

fn section_heading(ui: &mut egui::Ui, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .strong()
            .size(11.5)
            .color(ACCENT_SOFT_TEXT),
    );
    ui.add_space(4.0);
}

fn render_sound_card(app: &mut BrownNoiseApp, ui: &mut egui::Ui, btn_half_w: f32) {
    card_frame(card_bg(), 16, egui::Margin::same(12)).show(ui, |ui| {
        section_heading(ui, "Sound Character & Tone");

        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Soothing Warmth:").size(10.0));
            if ui
                .add(egui::Slider::new(&mut app.lpf, 100.0..=3000.0).suffix(" Hz"))
                .on_hover_text("Softens crisp high tones for a warmer bedroom sound.")
                .changed()
            {
                if let Some(engine) = &app.audio_engine {
                    engine.params.set_lpf(app.lpf);
                }
                app.save_settings();
            }
        });

        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Deep Bass Level:").size(10.0));
            if ui
                .add(egui::Slider::new(&mut app.hpf, 20.0..=500.0).suffix(" Hz"))
                .on_hover_text("Cuts low humming rumble to stay clean on small speakers.")
                .changed()
            {
                if let Some(engine) = &app.audio_engine {
                    engine.params.set_hpf(app.hpf);
                }
                app.save_settings();
            }
        });

        ui.add_space(6.0);
        ui.label(egui::RichText::new("Ambient Texture:").strong().size(10.0));
        let nature_options = [
            NatureSoundscape::Off,
            NatureSoundscape::RainOnWindow,
            NatureSoundscape::OceanSurf,
            NatureSoundscape::ForestBreeze,
            NatureSoundscape::RollingThunder,
        ];
        for chunk in nature_options.chunks(2) {
            ui.horizontal(|ui| {
                for &snd in chunk {
                    let selected = app.nature_sound == snd;
                    if pill_button(
                        ui,
                        snd.title(),
                        selected,
                        9.0,
                        Some(egui::vec2(btn_half_w, 24.0)),
                        10,
                    )
                    .clicked()
                    {
                        app.nature_sound = if selected && snd != NatureSoundscape::Off {
                            NatureSoundscape::Off
                        } else {
                            snd
                        };
                        if let Some(engine) = &app.audio_engine {
                            engine.params.set_nature_sound(app.nature_sound);
                        }
                        app.save_settings();
                    }
                }
            });
        }

        if app.nature_sound != NatureSoundscape::Off {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Texture Level:").size(9.5));
                if ui
                    .add(egui::Slider::new(&mut app.nature_volume, 0.0..=1.0).show_value(false))
                    .changed()
                {
                    if let Some(engine) = &app.audio_engine {
                        engine.params.set_nature_volume(app.nature_volume);
                    }
                    app.save_settings();
                }
                ui.label(
                    egui::RichText::new(format!("{:.0}%", app.nature_volume * 100.0)).size(9.0),
                );
            });
        }

        ui.add_space(6.0);
        ui.label(
            egui::RichText::new("Optional Sleep Tones:")
                .strong()
                .size(10.0),
        );
        let bands = [
            BrainwaveBand::Off,
            BrainwaveBand::Delta,
            BrainwaveBand::Theta,
            BrainwaveBand::Alpha,
            BrainwaveBand::Schumann,
        ];
        for chunk in bands.chunks(2) {
            ui.horizontal(|ui| {
                for &band in chunk {
                    let selected = app.binaural_band == band;
                    if pill_button(
                        ui,
                        band.title(),
                        selected,
                        9.0,
                        Some(egui::vec2(btn_half_w, 24.0)),
                        10,
                    )
                    .clicked()
                    {
                        app.binaural_band = if selected && band != BrainwaveBand::Off {
                            BrainwaveBand::Off
                        } else {
                            band
                        };
                        if let Some(engine) = &app.audio_engine {
                            engine.params.set_binaural_band(app.binaural_band);
                        }
                        app.save_settings();
                    }
                }
            });
        }

        if app.binaural_band != BrainwaveBand::Off {
            ui.horizontal(|ui| {
                for mode in [
                    AcousticDeliveryMode::Headphones,
                    AcousticDeliveryMode::NightstandSpeakers,
                ] {
                    if pill_button(
                        ui,
                        mode.title(),
                        app.delivery_mode == mode,
                        8.5,
                        Some(egui::vec2(btn_half_w, 22.0)),
                        9,
                    )
                    .on_hover_text(mode.description())
                    .clicked()
                    {
                        app.delivery_mode = mode;
                        if let Some(engine) = &app.audio_engine {
                            engine.params.set_delivery_mode(mode);
                        }
                        app.save_settings();
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Tone Level:").size(9.5));
                if ui
                    .add(
                        egui::Slider::new(&mut app.binaural_intensity, 0.0..=1.0).show_value(false),
                    )
                    .changed()
                {
                    if let Some(engine) = &app.audio_engine {
                        engine.params.set_binaural_intensity(app.binaural_intensity);
                    }
                    app.save_settings();
                }
                ui.label(
                    egui::RichText::new(format!("{:.0}%", app.binaural_intensity * 100.0))
                        .size(9.0),
                );
            });
        }

        ui.add_space(6.0);
        ui.label(
            egui::RichText::new("Speaker & Headphone Tone Presets:")
                .strong()
                .size(10.0),
        );
        let targets = [
            AcousticTargetProfile::FlatReference,
            AcousticTargetProfile::AirPodsHarman,
            AcousticTargetProfile::MacBookSpeakers,
            AcousticTargetProfile::AudiophileOpenBack,
            AcousticTargetProfile::NightstandBluetooth,
        ];
        for chunk in targets.chunks(2) {
            ui.horizontal(|ui| {
                for &target in chunk {
                    if pill_button(
                        ui,
                        target.title(),
                        app.acoustic_target == target,
                        9.0,
                        Some(egui::vec2(btn_half_w, 24.0)),
                        10,
                    )
                    .on_hover_text(target.description())
                    .clicked()
                    {
                        app.acoustic_target = target;
                        app.eq_gains = target.get_gains();
                        if let Some(engine) = &app.audio_engine {
                            for (b, &g) in app.eq_gains.iter().enumerate() {
                                engine.params.set_eq_gain(b, g);
                            }
                        }
                        app.save_settings();
                    }
                }
            });
        }
    });
}

fn render_routine_card(app: &mut BrownNoiseApp, ui: &mut egui::Ui, btn_half_w: f32) {
    card_frame(card_bg(), 16, egui::Margin::same(12)).show(ui, |ui| {
        section_heading(ui, "Bedside Routine & Morning Alarm");

        if ui
            .checkbox(
                &mut app.sleep_descent_enabled,
                egui::RichText::new("Fall-Asleep Volume Fade (softens over 45 min)").size(10.0),
            )
            .changed()
        {
            if let Some(engine) = &app.audio_engine {
                engine
                    .params
                    .set_sleep_descent_enabled(app.sleep_descent_enabled);
            }
            app.save_settings();
        }

        if ui
            .checkbox(
                &mut app.transient_shield_enabled,
                egui::RichText::new("Low-End Warmth Cushion").size(10.0),
            )
            .on_hover_text("Boosts lower frequencies to help smooth out room bumps and clicks.")
            .changed()
        {
            if let Some(engine) = &app.audio_engine {
                engine
                    .params
                    .set_transient_shield_enabled(app.transient_shield_enabled);
            }
            app.save_settings();
        }

        ui.add_space(6.0);
        ui.label(
            egui::RichText::new("Relaxing Breathing Rhythm:")
                .strong()
                .size(10.0),
        );
        let techniques = [
            BreathingTechnique::NaturalCycle,
            BreathingTechnique::Relaxing478,
            BreathingTechnique::BoxBreathing,
            BreathingTechnique::CoherentHRV,
        ];
        for chunk in techniques.chunks(2) {
            ui.horizontal(|ui| {
                for &tech in chunk {
                    let selected = app.breath_guide.technique == tech;
                    if pill_button(
                        ui,
                        tech.title(),
                        selected,
                        9.0,
                        Some(egui::vec2(btn_half_w, 24.0)),
                        10,
                    )
                    .on_hover_text(tech.description())
                    .clicked()
                    {
                        app.breath_guide.technique =
                            if selected && tech != BreathingTechnique::NaturalCycle {
                                BreathingTechnique::NaturalCycle
                            } else {
                                tech
                            };
                        app.breath_guide.elapsed_in_cycle = 0.0;
                        app.save_settings();
                    }
                }
            });
        }

        ui.add_space(6.0);
        if ui
            .checkbox(&mut app.alarm_enabled, "Enable Gentle Morning Alarm")
            .changed()
        {
            app.save_settings();
        }

        if app.alarm_enabled {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "Wake: {}",
                        format_12h(app.wake_hour, app.wake_minute)
                    ))
                    .size(9.5),
                );
                let mut hr = app.wake_hour;
                if ui
                    .add(egui::Slider::new(&mut hr, 0..=23).show_value(false))
                    .changed()
                {
                    app.wake_hour = hr;
                    app.save_settings();
                }
                let mut min = app.wake_minute;
                if ui
                    .add(egui::Slider::new(&mut min, 0..=59).step_by(5.0).suffix("m"))
                    .changed()
                {
                    app.wake_minute = min;
                    app.save_settings();
                }
            });

            for chunk in WakeSoundscape::all().chunks(2) {
                ui.horizontal(|ui| {
                    for &sound in chunk {
                        if pill_button(
                            ui,
                            sound.title(),
                            app.wake_sound == sound,
                            9.0,
                            Some(egui::vec2(btn_half_w, 24.0)),
                            10,
                        )
                        .clicked()
                        {
                            app.wake_sound = sound;
                            if let Some(engine) = &app.audio_engine {
                                engine.params.set_wake_sound(sound);
                            }
                            app.save_settings();
                        }
                    }
                });
            }

            let previewing = app.preview_end_time.is_some();
            let btn = egui::Button::new(
                egui::RichText::new(if previewing {
                    "Stop Preview"
                } else {
                    "Preview Alarm Sound (8s)"
                })
                .size(9.5)
                .color(egui::Color32::from_rgb(255, 215, 140)),
            )
            .fill(if previewing {
                egui::Color32::from_rgb(140, 50, 60)
            } else {
                egui::Color32::from_white_alpha(15)
            })
            .corner_radius(10);
            if ui.add(btn).clicked() {
                if previewing {
                    app.preview_end_time = None;
                    if let Some(engine) = &app.audio_engine {
                        engine.params.set_wake_progress(0.0);
                    }
                } else {
                    app.preview_end_time = Some(Instant::now() + Duration::from_secs(8));
                    app.ensure_audio_engine();
                    if let Some(engine) = &app.audio_engine {
                        engine.params.set_wake_sound(app.wake_sound);
                        engine.params.set_wake_progress(1.0);
                        engine.params.set_playing(true);
                    }
                }
            }
        }
    });
}

fn render_theme_card(app: &mut BrownNoiseApp, ui: &mut egui::Ui, btn_half_w: f32) {
    card_frame(card_bg(), 16, egui::Margin::same(12)).show(ui, |ui| {
        section_heading(ui, "Display Theme");
        ui.label(
            egui::RichText::new("Pick a dim palette, or Pure OLED True Black for minimal glow.")
                .size(8.5)
                .color(egui::Color32::from_white_alpha(150)),
        );
        ui.add_space(4.0);

        for chunk in BackgroundTheme::all().chunks(2) {
            ui.horizontal(|ui| {
                for &theme in chunk {
                    if pill_button(
                        ui,
                        theme.title(),
                        app.bg_theme == theme,
                        9.0,
                        Some(egui::vec2(btn_half_w, 24.0)),
                        10,
                    )
                    .clicked()
                    {
                        app.bg_theme = theme;
                        app.save_settings();
                    }
                }
            });
        }
    });
}
