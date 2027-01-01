//! Reviewed scientific context, embedded offline for read-only display.

use eframe::egui;
use serde::Deserialize;
use std::collections::HashSet;
use std::sync::OnceLock;

/// Single verified scientific or health-agency citation.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reference {
    /// Stable identifier referenced by [`Topic::references`].
    pub id: String,
    /// Full publication title.
    pub title: String,
    /// Author or issuing agency label.
    pub authors: String,
    /// Four-digit publication year.
    pub year: String,
    /// Allowlisted HTTPS URL (PubMed or NHLBI).
    pub url: String,
}

/// Topic tying implemented app behavior to peer-reviewed context and limits.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Topic {
    /// Stable identifier used as a UI widget salt.
    pub id: String,
    /// Display title shown in the collapsible header.
    pub title: String,
    /// Description of what the app actually implements.
    pub implementation: String,
    /// Summary of relevant research findings.
    pub evidence: String,
    /// Explicit scope limits and non-clinical caveats.
    pub limitation: String,
    /// IDs referencing entries in [`Evidence::references`].
    pub references: Vec<String>,
}

/// Root document parsed from the embedded `research/evidence.json`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    /// Review date string.
    pub reviewed: String,
    /// Introductory disclaimer displayed above the topic list.
    pub intro: String,
    /// Verified citations list.
    pub references: Vec<Reference>,
    /// Topics linking app features to citations.
    pub topics: Vec<Topic>,
}

/// Raw JSON text compiled into the binary for offline display.
pub const SOURCE: &str = include_str!("../research/evidence.json");

impl Evidence {
    /// Parses and validates schema, reference-graph integrity, and strict
    /// HTTPS URL allowlisting (PubMed or NHLBI only).
    pub fn parse(source: &str) -> Result<Self, String> {
        let evidence: Self = serde_json::from_str(source).map_err(|e| e.to_string())?;
        let mut ids = HashSet::new();
        for reference in &evidence.references {
            let pubmed = reference
                .url
                .strip_prefix("https://pubmed.ncbi.nlm.nih.gov/")
                .and_then(|p| p.strip_suffix('/'))
                .is_some_and(|p| !p.is_empty() && p.bytes().all(|c| c.is_ascii_digit()));
            let nhlbi = reference.url == "https://www.nhlbi.nih.gov/health/sleep/stages-of-sleep";
            if reference.id.is_empty()
                || !ids.insert(reference.id.as_str())
                || reference.title.trim().is_empty()
                || reference.authors.trim().is_empty()
                || reference.year.len() != 4
                || !reference.year.bytes().all(|c| c.is_ascii_digit())
                || !(pubmed || nhlbi)
            {
                return Err("Invalid or duplicate research reference".into());
            }
        }
        let mut topic_ids = HashSet::new();
        for topic in &evidence.topics {
            if topic.id.is_empty()
                || !topic_ids.insert(topic.id.as_str())
                || topic.title.trim().is_empty()
                || topic.implementation.trim().is_empty()
                || topic.evidence.trim().is_empty()
                || topic.limitation.trim().is_empty()
                || topic.references.iter().any(|id| !ids.contains(id.as_str()))
            {
                return Err("Invalid research topic or missing reference".into());
            }
        }
        if evidence.intro.trim().is_empty()
            || evidence.reviewed.is_empty()
            || evidence.topics.is_empty()
            || evidence.references.is_empty()
        {
            return Err("Incomplete research context".into());
        }
        Ok(evidence)
    }
}

/// Returns the lazily parsed and validated embedded [`Evidence`] document.
pub fn embedded() -> Result<&'static Evidence, &'static str> {
    static EVIDENCE: OnceLock<Result<Evidence, String>> = OnceLock::new();
    EVIDENCE
        .get_or_init(|| Evidence::parse(SOURCE))
        .as_ref()
        .map_err(String::as_str)
}

/// Renders embedded scientific sources inside compact collapsible headers.
/// Performs no network requests; links open in the default browser only when clicked.
pub fn show(ui: &mut egui::Ui) {
    let Ok(evidence) = embedded() else {
        ui.label("Research information is unavailable in this build.");
        return;
    };
    ui.label(egui::RichText::new(&evidence.intro).size(9.5));
    ui.small(format!("Sources reviewed {}", evidence.reviewed));
    ui.add_space(4.0);

    for topic in &evidence.topics {
        egui::CollapsingHeader::new(egui::RichText::new(&topic.title).strong().size(10.0))
            .id_salt(&topic.id)
            .default_open(false)
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new(format!("In the app: {}", topic.implementation)).size(9.5),
                );
                ui.label(egui::RichText::new(format!("Research: {}", topic.evidence)).size(9.5));
                ui.label(
                    egui::RichText::new(format!("Limits: {}", topic.limitation))
                        .size(9.5)
                        .color(egui::Color32::from_white_alpha(190)),
                );
                for id in &topic.references {
                    if let Some(reference) = evidence.references.iter().find(|r| &r.id == id) {
                        ui.horizontal_wrapped(|ui| {
                            ui.hyperlink_to(
                                format!(
                                    "{} ({}) — {}",
                                    reference.authors, reference.year, reference.title
                                ),
                                &reference.url,
                            );
                        });
                    }
                }
            });
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn reviewed_evidence_is_complete_and_referenced() {
        let data = Evidence::parse(SOURCE).expect("reviewed evidence must load");
        assert_eq!(data.references.len(), 12);
        assert_eq!(data.topics.len(), 7);
        let used: HashSet<_> = data
            .topics
            .iter()
            .flat_map(|t| t.references.iter())
            .collect();
        assert!(data.references.iter().all(|r| used.contains(&r.id)));
    }

    #[test]
    fn rejects_broken_reference_graph_and_untrusted_links() {
        let original: serde_json::Value = serde_json::from_str(SOURCE).unwrap();
        for replacement in [
            "http://pubmed.ncbi.nlm.nih.gov/22726808/",
            "https://pubmed.ncbi.nlm.nih.gov.evil.test/22726808/",
            "javascript:alert(1)",
        ] {
            let mut data = original.clone();
            data["references"][0]["url"] = replacement.into();
            assert!(Evidence::parse(&data.to_string()).is_err());
        }
        let mut data = original.clone();
        data["topics"][0]["references"][0] = "missing".into();
        assert!(Evidence::parse(&data.to_string()).is_err());
        let mut data = original;
        data["references"][1]["id"] = data["references"][0]["id"].clone();
        assert!(Evidence::parse(&data.to_string()).is_err());
    }

    #[test]
    fn ambient_flow_does_not_instruct_a_forty_second_breath() {
        use crate::breath_guide::{BreathingGuideState, BreathingTechnique};
        let mut guide = BreathingGuideState::new();
        for _ in 0..41 {
            guide.update(1.0);
            assert!(guide.current_phase_label.contains("Breathe Normally"));
        }
        assert_eq!(BreathingTechnique::CoherentHRV.total_cycle_seconds(), 11.0);
        assert!(BreathingTechnique::CoherentHRV
            .description()
            .contains("5.45"));
    }

    #[test]
    fn research_panel_lays_out_without_audio_or_network() {
        for width in [320.0, 760.0] {
            let context = egui::Context::default();
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 800.0),
                )),
                ..Default::default()
            };
            let mut output = context.run_ui(input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    egui::ScrollArea::vertical().show(ui, show);
                });
            });
            assert!(!output.shapes.is_empty());
            assert!(!output
                .platform_output
                .commands
                .iter()
                .any(|c| matches!(c, egui::OutputCommand::OpenUrl(_))));
            output.textures_delta.clear();
        }
    }
}
