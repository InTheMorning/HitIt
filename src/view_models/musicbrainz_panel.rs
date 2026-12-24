//! `MusicBrainz` lookup panel view-model.
//!
//! Pure projection of lookup results into strings and selection state used by
//! the shared `MusicBrainz` panel composite. Screens keep image resolution and
//! selection callbacks.

#![warn(clippy::pedantic)]

use crate::localization::{label, message, Value};
use crate::metadata::MusicBrainzLookupResult;
use crate::musicbrainz::MusicBrainzCandidate;

#[derive(Clone, Debug, Eq, PartialEq)]
#[must_use]
pub struct MusicBrainzPanelVm {
    trigger_label: String,
    candidate_title: Option<String>,
    candidate_subtitle: Option<String>,
    selected_index: Option<usize>,
    options: Vec<MusicBrainzCandidateOptionVm>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MusicBrainzCandidateOptionVm {
    pub label: String,
    pub selected: bool,
}

impl MusicBrainzPanelVm {
    pub fn new(result: &MusicBrainzLookupResult, requested_index: usize) -> Self {
        let selected = selected_candidate_index(result, requested_index);
        let selected_candidate = selected.and_then(|idx| result.lookup.candidates.get(idx));
        let trigger_label = selected_candidate.map_or_else(
            || label("item-musicbrainz-picker-empty").to_owned(),
            |candidate| {
                message(
                    "item-musicbrainz-picker",
                    &[("selection", musicbrainz_release_summary(candidate).into())],
                )
            },
        );
        let options = result
            .lookup
            .candidates
            .iter()
            .enumerate()
            .map(|(idx, candidate)| MusicBrainzCandidateOptionVm {
                label: musicbrainz_release_option_label(candidate),
                selected: selected == Some(idx),
            })
            .collect();

        Self {
            trigger_label,
            candidate_title: selected_candidate.map(|candidate| candidate.title.clone()),
            candidate_subtitle: selected_candidate
                .map(|candidate| musicbrainz_subtitle(selected.unwrap_or_default() + 1, candidate)),
            selected_index: selected,
            options,
        }
    }

    #[must_use]
    pub fn trigger_label(&self) -> &str {
        &self.trigger_label
    }

    #[must_use]
    pub fn candidate_title(&self) -> Option<&str> {
        self.candidate_title.as_deref()
    }

    #[must_use]
    pub fn candidate_subtitle(&self) -> Option<&str> {
        self.candidate_subtitle.as_deref()
    }

    #[must_use]
    pub fn selected_index(&self) -> Option<usize> {
        self.selected_index
    }

    #[must_use]
    pub fn options(&self) -> &[MusicBrainzCandidateOptionVm] {
        &self.options
    }

    #[must_use]
    pub fn has_candidates(&self) -> bool {
        !self.options.is_empty()
    }
}

fn selected_candidate_index(
    result: &MusicBrainzLookupResult,
    requested_index: usize,
) -> Option<usize> {
    if result.lookup.candidates.is_empty() {
        None
    } else if requested_index < result.lookup.candidates.len() {
        Some(requested_index)
    } else {
        Some(0)
    }
}

fn release_title(candidate: &MusicBrainzCandidate) -> &str {
    candidate
        .release_title
        .as_deref()
        .unwrap_or(&candidate.title)
}

fn musicbrainz_release_summary(candidate: &MusicBrainzCandidate) -> String {
    let summary = match (
        candidate.country.as_deref(),
        candidate.format.as_deref(),
        candidate.total_tracks.map(|count| {
            usize::try_from(count).map_or_else(|_| Value::from(count.to_string()), Value::from)
        }),
    ) {
        (Some(country), Some(format), Some(count)) => message(
            "tag-musicbrainz-country-format-tracks",
            &[
                ("country", country.into()),
                ("format", format.into()),
                ("count", count),
            ],
        ),
        (Some(country), None, Some(count)) => message(
            "tag-musicbrainz-country-tracks",
            &[("country", country.into()), ("count", count)],
        ),
        (None, Some(format), Some(count)) => message(
            "tag-musicbrainz-format-tracks",
            &[("format", format.into()), ("count", count)],
        ),
        (None, None, Some(count)) => message("tag-musicbrainz-tracks", &[("count", count)]),
        (Some(country), Some(format), None) => message(
            "tag-musicbrainz-country-format",
            &[("country", country.into()), ("format", format.into())],
        ),
        (Some(value), None, None) | (None, Some(value), None) => value.to_owned(),
        (None, None, None) => release_title(candidate).to_owned(),
    };
    if let Some(date) = candidate.release_date.as_deref() {
        message(
            "tag-musicbrainz-summary-with-date",
            &[("summary", summary.into()), ("date", date.into())],
        )
    } else {
        summary
    }
}

fn musicbrainz_release_option_label(candidate: &MusicBrainzCandidate) -> String {
    message(
        "tag-musicbrainz-release-option",
        &[
            ("summary", musicbrainz_release_summary(candidate).into()),
            ("release", release_title(candidate).into()),
        ],
    )
}

fn musicbrainz_subtitle(rank: usize, candidate: &MusicBrainzCandidate) -> String {
    let id = candidate
        .release_id
        .as_deref()
        .unwrap_or(&candidate.recording_id);
    let values = [
        ("rank", rank.into()),
        ("local", candidate.similarity_score.to_string().into()),
        ("id", id.into()),
    ];
    if let Some(score) = candidate.musicbrainz_score {
        let [rank, local, id] = values;
        message(
            "tag-musicbrainz-subtitle-with-score",
            &[rank, local, id, ("score", score.to_string().into())],
        )
    } else {
        message("tag-musicbrainz-subtitle", &values)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::musicbrainz::MusicBrainzLookup;

    fn result(candidates: Vec<MusicBrainzCandidate>) -> MusicBrainzLookupResult {
        MusicBrainzLookupResult {
            lookup: MusicBrainzLookup {
                query: "q".into(),
                candidates,
            },
            image: None,
        }
    }

    fn candidate(title: &str, release_id: &str, country: &str) -> MusicBrainzCandidate {
        MusicBrainzCandidate {
            title: title.into(),
            release_id: Some(release_id.into()),
            country: Some(country.into()),
            total_tracks: Some(10),
            similarity_score: 90,
            ..MusicBrainzCandidate::default()
        }
    }

    #[test]
    fn empty_lookup_projects_disabled_no_release_state() {
        let vm = MusicBrainzPanelVm::new(&result(Vec::new()), 0);
        assert_eq!(vm.trigger_label(), "MusicBrainz: No MusicBrainz release");
        assert_eq!(vm.candidate_title(), None);
        assert_eq!(vm.candidate_subtitle(), None);
        assert_eq!(vm.selected_index(), None);
        assert!(!vm.has_candidates());
    }

    #[test]
    fn selected_candidate_projects_title_subtitle_and_options() {
        let lookup = result(vec![
            candidate("First", "r1", "US"),
            candidate("Second", "r2", "CA"),
        ]);
        let vm = MusicBrainzPanelVm::new(&lookup, 1);

        assert!(vm.trigger_label().contains("CA"));
        assert_eq!(vm.candidate_title(), Some("Second"));
        assert!(vm
            .candidate_subtitle()
            .is_some_and(|value| value.contains("#2")));
        assert_eq!(vm.selected_index(), Some(1));
        assert_eq!(vm.options().len(), 2);
        assert!(!vm.options()[0].selected);
        assert!(vm.options()[1].selected);
    }

    #[test]
    fn adr_0162_musicbrainz_release_summary_covers_each_form() {
        for (country, format, count, expected) in [
            (Some("US"), Some("CD"), Some(0), "US - CD - 0 tracks"),
            (Some("US"), Some("CD"), Some(1), "US - CD - 1 track"),
            (Some("US"), Some("CD"), Some(2), "US - CD - 2 tracks"),
            (Some("US"), None, Some(0), "US - 0 tracks"),
            (Some("US"), None, Some(1), "US - 1 track"),
            (Some("US"), None, Some(2), "US - 2 tracks"),
            (None, Some("CD"), Some(0), "CD - 0 tracks"),
            (None, Some("CD"), Some(1), "CD - 1 track"),
            (None, Some("CD"), Some(2), "CD - 2 tracks"),
            (None, None, Some(0), "0 tracks"),
            (None, None, Some(1), "1 track"),
            (None, None, Some(2), "2 tracks"),
            (None, None, Some(-1), "-1 tracks"),
            (Some("US"), Some("CD"), None, "US - CD"),
            (Some("US"), None, None, "US"),
            (None, Some("CD"), None, "CD"),
            (None, None, None, "Release"),
        ] {
            let candidate = MusicBrainzCandidate {
                title: "Track".into(),
                release_title: Some("Release".into()),
                country: country.map(str::to_owned),
                format: format.map(str::to_owned),
                total_tracks: count,
                ..MusicBrainzCandidate::default()
            };
            assert_eq!(musicbrainz_release_summary(&candidate), expected);
        }
    }

    #[test]
    fn adr_0162_musicbrainz_picker_projects_complete_messages() {
        let mut release = candidate("Track", "release-id", "US");
        release.release_title = Some("Release".into());
        release.total_tracks = Some(1);
        release.release_date = Some("2026".into());
        release.musicbrainz_score = Some(99);
        let vm = MusicBrainzPanelVm::new(&result(vec![release]), 0);
        assert_eq!(vm.trigger_label(), "MusicBrainz: US - 1 track (2026)");
        assert_eq!(vm.options()[0].label, "US - 1 track (2026) - Release");
        assert_eq!(
            vm.candidate_subtitle(),
            Some("Best: #1 · 90% local · 99 MB · release-id")
        );

        let mut recording = candidate("Track", "release-id", "US");
        recording.release_id = None;
        recording.recording_id = "recording-id".into();
        let vm = MusicBrainzPanelVm::new(&result(vec![recording]), 0);
        assert_eq!(vm.options()[0].label, "US - 10 tracks - Track");
        assert_eq!(
            vm.candidate_subtitle(),
            Some("Best: #1 · 90% local · recording-id")
        );
    }

    #[test]
    fn invalid_selection_falls_back_to_first_candidate() {
        let lookup = result(vec![candidate("First", "r1", "US")]);
        let vm = MusicBrainzPanelVm::new(&lookup, 99);

        assert_eq!(vm.candidate_title(), Some("First"));
        assert_eq!(vm.selected_index(), Some(0));
        assert!(vm
            .candidate_subtitle()
            .is_some_and(|value| value.contains("#1")));
    }
}
