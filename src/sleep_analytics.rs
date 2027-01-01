//! Local app-session logs, self-reported rest ratings, and pure time-math helpers.
//!
//! No physiological sleep tracking is performed. Older records missing provenance
//! are preserved on disk as `LegacyUnknown` and excluded from summaries.

use crate::storage;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Returns minutes from `(now_hour, now_min)` until the next occurrence of
/// `(target_hour, target_min)` in `[1, 1440]`. Inputs are clamped to valid clock
/// ranges so arithmetic cannot overflow or panic.
pub fn calculate_mins_until_time(
    now_hour: u8,
    now_min: u8,
    target_hour: u8,
    target_min: u8,
) -> u32 {
    let cur_h = i32::from(now_hour.min(23));
    let cur_m = i32::from(now_min.min(59));
    let tgt_h = i32::from(target_hour.min(23));
    let tgt_m = i32::from(target_min.min(59));

    let diff = (tgt_h - cur_h) * 60 + (tgt_m - cur_m);
    let wrapped = if diff <= 0 { diff + 24 * 60 } else { diff };
    wrapped.clamp(1, 1440) as u32
}

/// Returns signed seconds from `(now_h, now_m, now_s)` to `(wake_h, wake_m)`,
/// wrapped cleanly to `[-43200, 43200]` across midnight.
pub fn calculate_secs_to_alarm(now_h: u8, now_m: u8, now_s: u8, wake_h: u8, wake_m: u8) -> i64 {
    let current_secs =
        i64::from(now_h.min(23)) * 3600 + i64::from(now_m.min(59)) * 60 + i64::from(now_s.min(59));
    let alarm_secs = i64::from(wake_h.min(23)) * 3600 + i64::from(wake_m.min(59)) * 60;

    let mut diff = alarm_secs - current_secs;
    if diff > 43_200 {
        diff -= 86_400;
    } else if diff < -43_200 {
        diff += 86_400;
    }
    diff
}

/// Returns wake-alarm ramp progress in `0.0..=1.0` inside the window from
/// 90 seconds before the alarm through 180 seconds after it.
pub fn calculate_wake_progress(secs_to_alarm: i64) -> Option<f32> {
    if (-180..=90).contains(&secs_to_alarm) {
        let prog = if secs_to_alarm > 0 {
            1.0 - (secs_to_alarm as f32 / 90.0)
        } else {
            1.0
        };
        Some(prog.clamp(0.0, 1.0))
    } else {
        None
    }
}

/// Time window used to filter local app-usage session summaries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnalyticsPeriod {
    /// Trailing 7 days.
    Week,
    /// Trailing 30 days.
    Month,
    /// Trailing 90 days.
    Quarter,
    /// Trailing 365 days.
    Year,
    /// All recorded entries (capped at 3650 days).
    AllTime,
}

impl AnalyticsPeriod {
    /// Plain-language display label for UI controls.
    pub fn title(&self) -> &'static str {
        match self {
            Self::Week => "7 Days",
            Self::Month => "30 Days",
            Self::Quarter => "90 Days",
            Self::Year => "1 Year",
            Self::AllTime => "All Time",
        }
    }

    /// Number of trailing days represented by this window.
    pub fn days(&self) -> i64 {
        match self {
            Self::Week => 7,
            Self::Month => 30,
            Self::Quarter => 90,
            Self::Year => 365,
            Self::AllTime => 3650,
        }
    }
}

/// Provenance tag distinguishing verified app sessions from standalone ratings
/// and legacy records lacking provenance.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionOrigin {
    /// Recorded start-to-stop playback session (`>= 1` minute).
    AppSession,
    /// User-entered rating without an associated playback session.
    StandaloneRating,
    /// Older record preserved on disk but excluded from summaries.
    #[default]
    #[serde(other)]
    LegacyUnknown,
}

/// Single persisted entry inside `sleep_history.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SleepSession {
    /// Provenance marker controlling inclusion in summary statistics.
    #[serde(default)]
    pub origin: SessionOrigin,
    /// UTC timestamp when the session or standalone rating began.
    pub start_time: Timestamp,
    /// Playback duration in whole minutes (`0` for standalone ratings).
    pub duration_minutes: u32,
    /// Display name of the active noise profile.
    pub profile_name: String,
    /// Whether optional beat tones were active during playback.
    pub binaural_used: bool,
    /// Whether an ambient nature layer was active during playback.
    pub nature_used: bool,
    /// Optional self-reported morning rest rating (`1..=7`).
    pub rest_rating: Option<u8>,
}

/// Tracks local app playback durations and optional self-reported ratings.
pub struct SleepAnalyticsTracker {
    /// All entries loaded from or recorded during this run.
    pub sessions: Vec<SleepSession>,
    /// Start timestamp of the currently running playback session, if any.
    pub current_session_start: Option<Timestamp>,
    /// Active summary window selected in the Help view.
    pub selected_period: AnalyticsPeriod,
    /// Whether to display the optional morning rating prompt card.
    pub show_survey_card: bool,
}

impl Default for SleepAnalyticsTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl SleepAnalyticsTracker {
    /// Max accepted history file size (10 MiB).
    pub const MAX_FILE_BYTES: u64 = 10 * 1024 * 1024;

    /// Returns the path to `sleep_history.json` inside the platform config directory.
    pub fn storage_path() -> Option<PathBuf> {
        storage::app_data_dir().map(|dir| dir.join("sleep_history.json"))
    }

    /// Creates a tracker and loads any valid existing history from disk.
    pub fn new() -> Self {
        let mut tracker = Self {
            sessions: Vec::new(),
            current_session_start: None,
            selected_period: AnalyticsPeriod::Week,
            show_survey_card: false,
        };
        tracker.load_from_disk();
        tracker
    }

    /// Replaces in-memory sessions with bounded, validated JSON from disk.
    pub fn load_from_disk(&mut self) {
        let Some(path) = Self::storage_path() else {
            return;
        };
        let Some(data) = storage::read_bounded_string(&path, Self::MAX_FILE_BYTES) else {
            return;
        };
        if let Ok(loaded) = serde_json::from_str::<Vec<SleepSession>>(&data) {
            self.sessions = loaded;
        }
    }

    /// Atomically persists the session list with owner-only permissions.
    pub fn save_to_disk(&self) {
        let Some(path) = Self::storage_path() else {
            return;
        };
        if let Ok(json) = serde_json::to_string_pretty(&self.sessions) {
            let _ = storage::write_atomic_private(&path, json.as_bytes());
        }
    }

    /// Marks the start timestamp of a new playback session.
    pub fn start_session(&mut self) {
        self.current_session_start = Some(Timestamp::now());
    }

    /// Finalizes the active playback session if it lasted at least one minute
    /// and prompts for an optional morning rating.
    pub fn end_session(&mut self, profile_name: &str, binaural: bool, nature: bool) {
        if let Some(start) = self.current_session_start.take() {
            let elapsed_secs = Timestamp::now().duration_since(start).as_secs().max(0);
            let duration_mins = (elapsed_secs / 60).min(u64::from(u32::MAX) as i64) as u32;

            if duration_mins >= 1 {
                self.sessions.push(SleepSession {
                    origin: SessionOrigin::AppSession,
                    start_time: start,
                    duration_minutes: duration_mins,
                    profile_name: profile_name.to_string(),
                    binaural_used: binaural,
                    nature_used: nature,
                    rest_rating: None,
                });
                self.save_to_disk();
                self.show_survey_card = true;
            }
        }
    }

    /// Clamps `rating` to `1..=7`, records it on the latest non-legacy session
    /// (or as a standalone entry), and writes history to disk.
    pub fn log_survey_rating(&mut self, rating: u8) {
        self.record_survey_rating(rating);
        self.save_to_disk();
    }

    fn record_survey_rating(&mut self, rating: u8) {
        let valid_rating = rating.clamp(1, 7);
        if let Some(last_session) = self
            .sessions
            .last_mut()
            .filter(|s| s.origin != SessionOrigin::LegacyUnknown)
        {
            last_session.rest_rating = Some(valid_rating);
        } else {
            self.sessions.push(SleepSession {
                origin: SessionOrigin::StandaloneRating,
                start_time: Timestamp::now(),
                duration_minutes: 0,
                profile_name: "Unspecified".to_string(),
                binaural_used: false,
                nature_used: false,
                rest_rating: Some(valid_rating),
            });
        }
    }

    /// Counts older entries excluded from summaries due to missing provenance.
    pub fn legacy_session_count(&self) -> usize {
        self.sessions
            .iter()
            .filter(|s| s.origin == SessionOrigin::LegacyUnknown)
            .count()
    }

    /// Returns non-legacy entries within the requested trailing `period`.
    pub fn filtered_sessions(&self, period: AnalyticsPeriod) -> Vec<&SleepSession> {
        let cutoff = Timestamp::now()
            .checked_sub(SignedDuration::from_hours(period.days().saturating_mul(24)))
            .unwrap_or(Timestamp::MIN);
        self.sessions
            .iter()
            .filter(|s| s.start_time >= cutoff && s.origin != SessionOrigin::LegacyUnknown)
            .collect()
    }

    /// Mean self-reported rest rating (`1.0..=7.0`) for `period`, if any exist.
    pub fn average_rating(&self, period: AnalyticsPeriod) -> Option<f32> {
        let list = self.filtered_sessions(period);
        let rated: Vec<u8> = list.iter().filter_map(|s| s.rest_rating).collect();
        if rated.is_empty() {
            None
        } else {
            let sum: u32 = rated.iter().map(|&r| u32::from(r)).sum();
            Some(sum as f32 / rated.len() as f32)
        }
    }

    /// Total recorded app playback hours inside `period`.
    pub fn total_restful_hours(&self, period: AnalyticsPeriod) -> f32 {
        let list = self.filtered_sessions(period);
        let total_mins: u64 = list.iter().map(|s| u64::from(s.duration_minutes)).sum();
        total_mins as f32 / 60.0
    }

    /// Mean recorded duration (hours) across sessions with positive duration.
    pub fn average_session_hours(&self, period: AnalyticsPeriod) -> f32 {
        let count = self
            .filtered_sessions(period)
            .iter()
            .filter(|s| s.duration_minutes > 0)
            .count();
        if count == 0 {
            0.0
        } else {
            self.total_restful_hours(period) / count as f32
        }
    }

    /// Planning estimate: `(cycles * 90 mins) + a fixed 15-minute settling allowance`.
    /// Does not measure sleep onset, sleep stages, or predict awakening stage.
    pub fn calculate_ideal_bedtime(wake_hour: u8, wake_minute: u8, sleep_cycles: u32) -> (u8, u8) {
        let cycles = i64::from(sleep_cycles.min(16));
        let total_sleep_mins = cycles * 90 + 15;
        let wake_total_mins = i64::from(wake_hour.min(23)) * 60 + i64::from(wake_minute.min(59));
        let normalized = (wake_total_mins - total_sleep_mins).rem_euclid(24 * 60);
        ((normalized / 60) as u8, (normalized % 60) as u8)
    }

    /// Returns elapsed whole seconds for the active playback session, if running.
    pub fn current_session_elapsed_seconds(&self) -> Option<u64> {
        self.current_session_start
            .map(|start| Timestamp::now().duration_since(start).as_secs().max(0) as u64)
    }

    /// Formats up to four most recent entries for display in the Help view.
    pub fn recent_sessions_summary(&self) -> Vec<String> {
        let tz = TimeZone::system();
        self.sessions
            .iter()
            .rev()
            .take(4)
            .map(|s| {
                let hrs = s.duration_minutes as f32 / 60.0;
                let date_str = s
                    .start_time
                    .to_zoned_datetime(tz.clone())
                    .strftime("%b %d")
                    .to_string();
                let bin_tag = if s.binaural_used {
                    " • Beat Tone"
                } else {
                    ""
                };
                let nat_tag = if s.nature_used { " • Nature" } else { "" };
                let rating_tag = match s.rest_rating {
                    Some(r) => format!(" • {r}/7"),
                    None => String::new(),
                };
                if s.origin == SessionOrigin::LegacyUnknown {
                    format!("• {date_str}: Legacy record (excluded from summaries)")
                } else if s.origin == SessionOrigin::StandaloneRating {
                    format!("• {date_str}: Standalone rating{rating_tag} (no session duration)")
                } else {
                    format!(
                        "• {date_str}: {hrs:.1} hrs ({}{}{}{})",
                        s.profile_name, bin_tag, nat_tag, rating_tag
                    )
                }
            })
            .collect()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod evidence_integrity_tests {
    use super::*;

    fn empty_tracker() -> SleepAnalyticsTracker {
        SleepAnalyticsTracker {
            sessions: Vec::new(),
            current_session_start: None,
            selected_period: AnalyticsPeriod::Week,
            show_survey_card: false,
        }
    }

    #[test]
    fn rating_without_session_does_not_invent_duration_or_sound_use() {
        let mut tracker = empty_tracker();
        tracker.record_survey_rating(6);
        let record = &tracker.sessions[0];
        assert_eq!(record.duration_minutes, 0);
        assert_eq!(record.profile_name, "Unspecified");
        assert!(!record.binaural_used && !record.nature_used);
        assert_eq!(record.rest_rating, Some(6));
        assert_eq!(tracker.total_restful_hours(AnalyticsPeriod::Week), 0.0);
        assert_eq!(tracker.average_session_hours(AnalyticsPeriod::Week), 0.0);
        assert_eq!(tracker.average_rating(AnalyticsPeriod::Week), Some(6.0));
    }

    #[test]
    fn legacy_history_is_preserved_but_excluded_from_metrics_and_new_ratings() {
        let original = serde_json::json!({
            "start_time": "2026-10-12T22:15:00-04:00",
            "duration_minutes": 465,
            "profile_name": "Deep Warmth",
            "binaural_used": true,
            "nature_used": true,
            "rest_rating": 7
        });
        let legacy: SleepSession = serde_json::from_value(original).unwrap();
        assert_eq!(legacy.origin, SessionOrigin::LegacyUnknown);
        let mut tracker = empty_tracker();
        tracker.sessions.push(legacy);
        assert_eq!(tracker.legacy_session_count(), 1);
        assert!(tracker.filtered_sessions(AnalyticsPeriod::Week).is_empty());
        assert!(tracker.average_rating(AnalyticsPeriod::Week).is_none());
        assert_eq!(tracker.total_restful_hours(AnalyticsPeriod::Week), 0.0);
        assert!(tracker.recent_sessions_summary()[0].contains("Legacy record"));
        tracker.record_survey_rating(2);
        assert_eq!(tracker.sessions.len(), 2);
        assert_eq!(tracker.average_rating(AnalyticsPeriod::Week), Some(2.0));
    }
}

#[cfg(kani)]
mod kani_proofs {
    use super::*;

    #[kani::proof]
    fn proof_mins_until_time_bounds() {
        let mins = calculate_mins_until_time(kani::any(), kani::any(), kani::any(), kani::any());
        assert!((1..=1440).contains(&mins));
    }

    #[kani::proof]
    fn proof_secs_to_alarm_bounds() {
        let diff = calculate_secs_to_alarm(
            kani::any(),
            kani::any(),
            kani::any(),
            kani::any(),
            kani::any(),
        );
        assert!((-43_200..=43_200).contains(&diff));
    }

    #[kani::proof]
    fn proof_wake_progress_bounds() {
        if let Some(p) = calculate_wake_progress(kani::any()) {
            assert!(p.is_finite() && (0.0..=1.0).contains(&p));
        }
    }

    #[kani::proof]
    fn proof_ideal_bedtime_bounds() {
        let (h, m) =
            SleepAnalyticsTracker::calculate_ideal_bedtime(kani::any(), kani::any(), kani::any());
        assert!(h < 24 && m < 60);
    }
}
