//! Adversarial boundary tests, deterministic DSP fuzzing, storage security
//! tests, and static containment / CI SHA-pinning invariants.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use brown_noise_core::*;
use std::fs;
use std::path::Path;

const ADVERSARIAL_F32: [f32; 11] = [
    f32::NAN,
    f32::INFINITY,
    f32::NEG_INFINITY,
    f32::MIN,
    f32::MAX,
    f32::MIN_POSITIVE,
    f32::from_bits(1), // smallest subnormal
    -0.0,
    0.0,
    -999_999.0,
    999_999.0,
];

#[test]
fn proof_sanitize_f32_rejects_all_non_finite_and_out_of_range() {
    for &x in &ADVERSARIAL_F32 {
        let out = sanitize_f32(x, 0.0, 1.0, 0.5);
        assert!(out.is_finite(), "non-finite output for {x:?}");
        assert!(
            (0.0..=1.0).contains(&out),
            "out-of-range output {out} for {x:?}"
        );
    }
}

#[test]
fn proof_settings_sanitized_survives_adversarial_inputs() {
    for &x in &ADVERSARIAL_F32 {
        let s = AppSettings {
            volume: x,
            lpf: x,
            hpf: x,
            profile_code: u8::MAX,
            eq_gains: [x; 10],
            timer_mins: u32::MAX,
            binaural_band_code: u8::MAX,
            binaural_intensity: x,
            nature_sound_code: u8::MAX,
            nature_volume: x,
            bg_theme_code: u8::MAX,
            breathing_technique_code: u8::MAX,
            acoustic_target_code: u8::MAX,
            wake_hour: u8::MAX,
            wake_minute: u8::MAX,
            wake_sound_code: u8::MAX,
            alarm_enabled: true,
            delivery_mode_code: u8::MAX,
            sleep_descent_enabled: true,
            transient_shield_enabled: true,
        }
        .sanitized();

        assert!(s.volume.is_finite() && (0.0..=1.0).contains(&s.volume));
        assert!(s.lpf.is_finite() && (100.0..=3000.0).contains(&s.lpf));
        assert!(s.hpf.is_finite() && (20.0..=500.0).contains(&s.hpf));
        assert!(s
            .eq_gains
            .iter()
            .all(|g| g.is_finite() && (0.0..=2.5).contains(g)));
        assert!(s.timer_mins <= 1440);
        assert!(s.binaural_intensity.is_finite() && (0.0..=1.0).contains(&s.binaural_intensity));
        assert!(s.nature_volume.is_finite() && (0.0..=1.0).contains(&s.nature_volume));
        assert!(s.bg_theme_code <= 6);
        assert!(s.wake_hour <= 23);
        assert!(s.wake_minute <= 59);
    }
}

#[test]
fn proof_dsp_primitives_bounded_and_finite() {
    for &prev in &ADVERSARIAL_F32 {
        for &white in &ADVERSARIAL_F32 {
            let out = brown_integrator_step(prev, white);
            assert!(
                out.is_finite() && (-1.0..=1.0).contains(&out),
                "integrator out of bounds: {out} for ({prev:?}, {white:?})"
            );
        }
        let limited = soft_limit(prev);
        assert!(
            limited.is_finite() && (-LIMITER_CEILING..=LIMITER_CEILING).contains(&limited),
            "limiter out of bounds: {limited} for {prev:?}"
        );
    }
}

#[test]
fn proof_dsp_kernel_bounded_under_adversarial_inputs() {
    let profiles = [Profile::Deep, Profile::Ocean, Profile::Delta, Profile::Pure];
    let natures = [
        NatureSoundscape::Off,
        NatureSoundscape::RainOnWindow,
        NatureSoundscape::OceanSurf,
        NatureSoundscape::ForestBreeze,
        NatureSoundscape::RollingThunder,
    ];
    let bands = [
        BrainwaveBand::Off,
        BrainwaveBand::Delta,
        BrainwaveBand::Theta,
        BrainwaveBand::Alpha,
        BrainwaveBand::Schumann,
    ];
    let wakes = WakeSoundscape::all();

    for &sr in &ADVERSARIAL_F32 {
        let mut kernel = DspKernel::new(sr);
        for (i, &val) in ADVERSARIAL_F32.iter().enumerate() {
            let inputs = DspInputs {
                playing: true,
                volume: val,
                lpf_hz: val,
                hpf_hz: val,
                profile: profiles[i % profiles.len()],
                timer_fade_mult: val,
                wake_sound: wakes[i % wakes.len()],
                wake_progress: val,
                eq_gains: [val; 10],
                binaural_band: bands[i % bands.len()],
                binaural_intensity: val,
                delivery_mode: if i % 2 == 0 {
                    AcousticDeliveryMode::Headphones
                } else {
                    AcousticDeliveryMode::NightstandSpeakers
                },
                nature_sound: natures[i % natures.len()],
                nature_volume: val,
                sleep_descent_enabled: i % 2 == 0,
                session_elapsed_secs: if i % 2 == 0 { u32::MAX } else { 0 },
                transient_shield_enabled: i % 3 == 0,
            };
            for _ in 0..32 {
                let (l, r) = kernel.next_frame(&inputs);
                assert!(l.is_finite() && l.abs() <= LIMITER_CEILING);
                assert!(r.is_finite() && r.abs() <= LIMITER_CEILING);
            }
        }

        // Verify clean silence reset
        let stopped = DspInputs {
            playing: false,
            ..Default::default()
        };
        let mut last = (1.0, 1.0);
        for _ in 0..20_000 {
            last = kernel.next_frame(&stopped);
            assert!(last.0.is_finite() && last.0.abs() <= LIMITER_CEILING);
            assert!(last.1.is_finite() && last.1.abs() <= LIMITER_CEILING);
        }
        assert_eq!(last, (0.0, 0.0));
    }
}

#[test]
fn fuzz_dsp_kernel_100k_frames_deterministic() {
    fn next_u64(state: &mut u64) -> u64 {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        *state
    }
    fn next_f32(state: &mut u64) -> f32 {
        ((next_u64(state) as u32) as f32) / (u32::MAX as f32)
    }

    let mut state: u64 = 0xD1B5_4A32_D192_ED03;
    let mut kernel = DspKernel::new(48_000.0);
    let mut inputs = DspInputs {
        playing: true,
        ..Default::default()
    };

    for frame in 0..100_000usize {
        if frame.is_multiple_of(256) {
            inputs.playing = !next_u64(&mut state).is_multiple_of(10);
            inputs.volume = next_f32(&mut state) * 1.5;
            inputs.lpf_hz = 50.0 + next_f32(&mut state) * 4000.0;
            inputs.hpf_hz = next_f32(&mut state) * 700.0;
            inputs.profile = Profile::from_u8((next_u64(&mut state) % 4) as u8);
            inputs.timer_fade_mult = next_f32(&mut state);
            inputs.wake_sound = WakeSoundscape::from_u8((next_u64(&mut state) % 4) as u8);
            inputs.wake_progress = next_f32(&mut state);
            inputs.binaural_band = BrainwaveBand::from_u8((next_u64(&mut state) % 5) as u8);
            inputs.binaural_intensity = next_f32(&mut state);
            inputs.delivery_mode = AcousticDeliveryMode::from_u8((next_u64(&mut state) % 2) as u8);
            inputs.nature_sound = NatureSoundscape::from_u8((next_u64(&mut state) % 5) as u8);
            inputs.nature_volume = next_f32(&mut state);
            inputs.sleep_descent_enabled = next_u64(&mut state).is_multiple_of(2);
            inputs.transient_shield_enabled = next_u64(&mut state).is_multiple_of(2);
            inputs.session_elapsed_secs = (next_u64(&mut state) % 10_000) as u32;
            for g in &mut inputs.eq_gains {
                *g = next_f32(&mut state) * 3.0;
            }
        }
        let (l, r) = kernel.next_frame(&inputs);
        assert!(l.is_finite() && l.abs() <= LIMITER_CEILING);
        assert!(r.is_finite() && r.abs() <= LIMITER_CEILING);
    }
}

#[test]
fn proof_time_math_domains_exhaustive_edges() {
    for now_h in [0u8, 1, 12, 23, 24, 255] {
        for now_m in [0u8, 30, 59, 60, 255] {
            for tgt_h in [0u8, 6, 12, 23, 255] {
                for tgt_m in [0u8, 15, 59, 255] {
                    let mins = calculate_mins_until_time(now_h, now_m, tgt_h, tgt_m);
                    assert!((1..=1440).contains(&mins));

                    let secs = calculate_secs_to_alarm(now_h, now_m, 59, tgt_h, tgt_m);
                    assert!((-43_200..=43_200).contains(&secs));

                    if let Some(p) = calculate_wake_progress(secs) {
                        assert!(p.is_finite() && (0.0..=1.0).contains(&p));
                    }
                }
            }
        }
    }
}

#[test]
fn storage_atomic_write_permissions_symlink_and_size_guards() {
    let base =
        std::env::temp_dir().join(format!("brown_noise_storage_test_{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&base).unwrap();

    let target = base.join("settings.json");
    let payload = br#"{"ok":true}"#;
    write_atomic_private(&target, payload).unwrap();
    assert_eq!(
        read_bounded_string(&target, payload.len() as u64).as_deref(),
        Some(r#"{"ok":true}"#)
    );
    assert!(
        read_bounded_string(&target, payload.len() as u64 - 1).is_none(),
        "oversized file must be rejected at exact boundary"
    );
    assert!(
        read_bounded_string(&base, 1024).is_none(),
        "directories must be rejected"
    );

    #[cfg(unix)]
    {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let mode = fs::metadata(&target).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "settings file must be owner-only (0600)");

        let link = base.join("link.json");
        symlink(&target, &link).unwrap();
        assert!(
            read_bounded_string(&link, 1024).is_none(),
            "symlinks must be rejected"
        );

        let real_dir = base.join("real_dir");
        fs::create_dir_all(&real_dir).unwrap();
        let sym_dir = base.join("sym_dir");
        symlink(&real_dir, &sym_dir).unwrap();
        assert!(
            write_atomic_private(&sym_dir.join("settings.json"), payload).is_err(),
            "writes inside symlinked parent directories must be rejected"
        );
    }

    let _ = fs::remove_dir_all(&base);
}

fn collect_rs_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

#[test]
fn proof_breathing_guide_survives_adversarial_inputs() {
    let techniques = [
        BreathingTechnique::NaturalCycle,
        BreathingTechnique::Relaxing478,
        BreathingTechnique::BoxBreathing,
        BreathingTechnique::CoherentHRV,
    ];
    for technique in techniques {
        let total = technique.total_cycle_seconds();
        for &elapsed in &ADVERSARIAL_F32 {
            for &dt in &ADVERSARIAL_F32 {
                let mut guide = BreathingGuideState {
                    technique,
                    elapsed_in_cycle: elapsed,
                    current_phase_label: "",
                    expansion_factor: 0.5,
                };
                guide.update(dt);
                assert!(
                    guide.elapsed_in_cycle.is_finite()
                        && (0.0..=total).contains(&guide.elapsed_in_cycle),
                    "invalid elapsed_in_cycle {} for {technique:?} (init={elapsed:?}, dt={dt:?})",
                    guide.elapsed_in_cycle
                );
                assert!(
                    guide.expansion_factor.is_finite()
                        && (0.0..=1.0).contains(&guide.expansion_factor),
                    "invalid expansion_factor {} for {technique:?} (init={elapsed:?}, dt={dt:?})",
                    guide.expansion_factor
                );
            }
        }
    }
}

#[test]
fn static_containment_and_zero_leak_invariants() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let src_forbidden = [
        "std::process::Command",
        "std::net",
        "TcpStream",
        "UdpSocket",
        "RwLock",
        "/tmp/",
        "/usr/bin/curl",
        "NSMicrophoneUsageDescription",
    ];
    let mut rs_files = Vec::new();
    collect_rs_files(&root.join("src"), &mut rs_files);
    assert!(!rs_files.is_empty());
    for path in rs_files {
        let text = fs::read_to_string(&path).unwrap();
        for needle in src_forbidden {
            assert!(
                !text.contains(needle),
                "forbidden token {needle:?} found in {}",
                path.display()
            );
        }
    }

    let leak_forbidden = ["/Users/", "/home/", "BEGIN PRIVATE KEY", "@gmail.com"];
    for rel in [
        "README.md",
        "SECURITY.md",
        "CONTRIBUTING.md",
        "CODE_OF_CONDUCT.md",
        "SUPPORT.md",
        "CITATION.cff",
        "CHANGELOG.md",
        "LICENSE",
        "rustfmt.toml",
        "build_dmg.sh",
        ".github/ISSUE_TEMPLATE/config.yml",
        "docs/ARCHITECTURE.md",
        "docs/BUILD.md",
        "docs/FORMAL_VERIFICATION.md",
        "docs/SCIENCE.md",
        "docs/SECURE_RUST_BLUEPRINT.md",
        "docs/UPDATING.md",
        ".github/workflows/formal-verification.yml",
    ] {
        let text = fs::read_to_string(root.join(rel)).unwrap();
        for needle in leak_forbidden {
            assert!(
                !text.to_lowercase().contains(&needle.to_lowercase()),
                "leak token {needle:?} found in {rel}"
            );
        }
    }
    let build_script = fs::read_to_string(root.join("build_dmg.sh")).unwrap();
    assert!(!build_script.contains("NSMicrophoneUsageDescription"));

    // Verify all external GitHub Actions are pinned to full 40-hex-character commit SHAs.
    let workflows_dir = root.join(".github/workflows");
    let mut workflow_count = 0usize;
    for entry in fs::read_dir(&workflows_dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("yml") {
            continue;
        }
        workflow_count += 1;
        let text = fs::read_to_string(&path).unwrap();
        for (line_no, line) in text.lines().enumerate() {
            let trimmed = line.trim();
            if trimmed.starts_with('#') {
                continue;
            }
            if let Some(rest) = trimmed
                .strip_prefix("uses:")
                .or_else(|| trimmed.strip_prefix("- uses:").map(|s| s.trim_start()))
            {
                let spec = rest.trim().split('#').next().unwrap().trim();
                if spec.starts_with("./") {
                    continue;
                }
                let (_, sha) = spec.split_once('@').unwrap_or_else(|| {
                    panic!(
                        "unpinned action {spec:?} in {}:{}",
                        path.display(),
                        line_no + 1
                    )
                });
                assert!(
                    sha.len() == 40 && sha.bytes().all(|b| b.is_ascii_hexdigit()),
                    "action {spec:?} in {}:{} must be pinned to a 40-hex commit SHA",
                    path.display(),
                    line_no + 1
                );
            }
        }
    }
    assert!(workflow_count >= 3);
}
