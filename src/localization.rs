//! HitIt labels and messages (musicindex ADR 0162).

use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};

use fluent_bundle::{concurrent::FluentBundle, FluentArgs, FluentResource, FluentValue};
use icu_locale_core::{subtags::region, Locale};
use musicindex_language::Language;

const ENGLISH_FILES: &[&str] = &[
    include_str!("assets/locales/en/shell.ftl"),
    include_str!("assets/locales/en/library.ftl"),
    include_str!("assets/locales/en/item.ftl"),
    include_str!("assets/locales/en/search.ftl"),
    include_str!("assets/locales/en/playlist.ftl"),
    include_str!("assets/locales/en/show.ftl"),
    include_str!("assets/locales/en/studio.ftl"),
    include_str!("assets/locales/en/settings.ftl"),
    include_str!("assets/locales/en/tag.ftl"),
    include_str!("assets/locales/en/startup.ftl"),
];
const LANGUAGE_FILES: &[(&str, &[&str])] = &[("en", ENGLISH_FILES)];
const UNAVAILABLE: &str = "Text not available";

type Bundle = FluentBundle<FluentResource>;

static TEXT: LazyLock<Localization> = LazyLock::new(|| {
    let language = if cfg!(test) {
        Language::En
    } else {
        select_language(sys_locale::get_locales(), LANGUAGE_FILES)
    };
    Localization::new(language, LANGUAGE_FILES)
});
static LABELS: LazyLock<Mutex<HashMap<String, &'static str>>> = LazyLock::new(Mutex::default);
static SHARED_LABELS: LazyLock<Mutex<HashSet<&'static str>>> = LazyLock::new(Mutex::default);
static MISSING_KEYS: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Mutex::default);

pub(crate) enum Value<'a> {
    Count(usize),
    Text(std::borrow::Cow<'a, str>),
}

impl From<usize> for Value<'_> {
    fn from(value: usize) -> Self {
        Self::Count(value)
    }
}

impl<'a> From<&'a str> for Value<'a> {
    fn from(value: &'a str) -> Self {
        Self::Text(value.into())
    }
}

impl From<String> for Value<'_> {
    fn from(value: String) -> Self {
        Self::Text(value.into())
    }
}

pub(crate) fn label(key: &str) -> &'static str {
    let mut labels = LABELS.lock().expect("lock the labels");
    if let Some(text) = labels.get(key) {
        return text;
    }
    let Some(text) = TEXT.format(key, None) else {
        return missing_text(key);
    };
    // The label keeps the same address until HitIt exits.
    let text: &'static str = Box::leak(text.into_boxed_str());
    labels.insert(key.to_owned(), text);
    text
}

/// Keeps a label of a shared crate until `HitIt` exits
///
/// Use it only for a word from a fixed set, such as a role or a release kind. Each different text uses memory
/// until `HitIt` exits.
pub(crate) fn shared_label(text: String) -> &'static str {
    let mut labels = SHARED_LABELS.lock().expect("lock the shared labels");
    if let Some(label) = labels.get(text.as_str()) {
        return label;
    }
    let label: &'static str = Box::leak(text.into_boxed_str());
    labels.insert(label);
    label
}

pub(crate) fn language() -> Language {
    TEXT.language
}

pub(crate) fn message(key: &str, values: &[(&str, Value<'_>)]) -> String {
    let args: FluentArgs<'_> = values
        .iter()
        .map(|(name, value)| {
            let value = match value {
                Value::Count(count) => FluentValue::from(*count),
                Value::Text(text) => FluentValue::from(text.as_ref()),
            };
            (*name, value)
        })
        .collect();
    TEXT.format(key, Some(&args))
        .unwrap_or_else(|| missing_text(key).to_owned())
}

fn missing_text(key: &str) -> &'static str {
    let mut missing = MISSING_KEYS.lock().expect("lock the missing keys");
    if !missing.contains(key) {
        eprintln!("HitIt cannot format the label `{key}`.");
        missing.insert(key.to_owned());
    }
    UNAVAILABLE
}

fn sources_for<'a>(language: Language, files: &[(&str, &'a [&'a str])]) -> &'a [&'a str] {
    files
        .iter()
        .find(|(tag, _)| *tag == language.tag())
        .map_or(&[], |(_, sources)| sources)
}

fn select_language(
    locales: impl IntoIterator<Item = impl AsRef<str>>,
    files: &[(&str, &[&str])],
) -> Language {
    let has_french = !sources_for(Language::Fr, files).is_empty();
    locales
        .into_iter()
        .filter_map(|locale| locale.as_ref().replace('_', "-").parse::<Locale>().ok())
        .find_map(|locale| match locale.id.language.as_str() {
            "en" => Some(Language::En),
            "fr" if has_french && locale.id.region == Some(region!("CA")) => Some(Language::FrCa),
            "fr" if has_french => Some(Language::Fr),
            _ => None,
        })
        .unwrap_or(Language::En)
}

struct Localization {
    language: Language,
    selected: Option<Bundle>,
    english: Bundle,
}

impl Localization {
    fn new(language: Language, files: &[(&str, &[&str])]) -> Self {
        let selected = if language == Language::En {
            None
        } else {
            let mut bundle = build_bundle(language, sources_for(Language::Fr, files));
            if language == Language::FrCa {
                for source in sources_for(Language::FrCa, files) {
                    let resource =
                        FluentResource::try_new((*source).to_owned()).expect("parse a Fluent file");
                    bundle.add_resource_overriding(resource);
                }
            }
            Some(bundle)
        };
        Self {
            language,
            selected,
            english: build_bundle(Language::En, sources_for(Language::En, files)),
        }
    }

    fn format(&self, key: &str, args: Option<&FluentArgs<'_>>) -> Option<String> {
        self.selected
            .as_ref()
            .and_then(|bundle| format_text(bundle, key, args))
            .or_else(|| format_text(&self.english, key, args))
    }
}

fn build_bundle(language: Language, sources: &[&str]) -> Bundle {
    let tag = language.tag().parse().expect("parse a Fluent language tag");
    let mut bundle = Bundle::new_concurrent(vec![tag]);
    bundle.set_use_isolating(false);
    bundle.set_formatter(Some(language.number_formatter()));
    for source in sources {
        let resource = FluentResource::try_new((*source).to_owned()).expect("parse a Fluent file");
        bundle.add_resource(resource).expect("add a Fluent file");
    }
    bundle
}

fn format_text(bundle: &Bundle, key: &str, args: Option<&FluentArgs<'_>>) -> Option<String> {
    let message = bundle.get_message(key)?;
    let mut errors = Vec::new();
    let text = bundle.format_pattern(message.value()?, args, &mut errors);
    (errors.is_empty() && !text.trim().is_empty()).then(|| text.into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_FILES: &[(&str, &[&str])] = &[
        ("en", ENGLISH_FILES),
        (
            "fr",
            &["shell-inbox-tracks-title = Pistes
shell-inbox-setup-title = Configuration
shell-inbox-feed-updates-accessible =
    { $count ->
        [one] Appliquer les mises à jour à { $count } flux
       *[other] Appliquer les mises à jour à { $count } flux
    }"],
        ),
    ];
    const QUEBEC_FILES: &[&str] = &["shell-inbox-tracks-title = Chansons"];

    #[test]
    fn adr_0162_english_is_selected_with_only_english_files() {
        assert_eq!(
            select_language(["fr-CA", "fr"], LANGUAGE_FILES),
            Language::En
        );
        assert_eq!(language(), Language::En);
    }

    #[test]
    fn adr_0162_quebec_uses_overrides_then_french_then_english() {
        let files = [SAMPLE_FILES[0], SAMPLE_FILES[1], ("fr-CA", QUEBEC_FILES)];
        for (locale, expected_language, tracks) in [
            ("fr-CA", Language::FrCa, "Chansons"),
            ("fr", Language::Fr, "Pistes"),
            ("fr-BE", Language::Fr, "Pistes"),
        ] {
            let language = select_language([locale], &files);
            assert_eq!(language, expected_language);
            let text = Localization::new(language, &files);
            for (key, expected) in [
                ("shell-inbox-tracks-title", tracks),
                ("shell-inbox-setup-title", "Configuration"),
                ("shell-inbox-updates-title", "Updates"),
            ] {
                assert_eq!(text.format(key, None).as_deref(), Some(expected));
            }
        }
    }

    #[test]
    fn adr_0162_counts_use_the_label_language() {
        let french_key = "shell-inbox-feed-updates-accessible";
        let french = Localization::new(Language::Fr, SAMPLE_FILES);
        let quebec = Localization::new(select_language(["fr-CA"], SAMPLE_FILES), SAMPLE_FILES);
        for (count, en, fr) in [
            (
                0,
                "Apply updates to 0 feeds",
                "Appliquer les mises à jour à 0 flux",
            ),
            (
                1,
                "Apply updates to 1 feed",
                "Appliquer les mises à jour à 1 flux",
            ),
            (
                2,
                "Apply updates to 2 feeds",
                "Appliquer les mises à jour à 2 flux",
            ),
            (
                1_000,
                "Apply updates to 1,000 feeds",
                "Appliquer les mises à jour à 1\u{202f}000 flux",
            ),
        ] {
            let args = FluentArgs::from_iter([("count", count)]);
            assert_eq!(
                message(
                    "shell-inbox-feed-updates-accessible",
                    &[("count", count.into())]
                ),
                en
            );
            assert_eq!(french.format(french_key, Some(&args)).as_deref(), Some(fr));
        }
        let args = FluentArgs::from_iter([("count", 1_000)]);
        assert_eq!(
            quebec.format(french_key, Some(&args)).as_deref(),
            Some("Appliquer les mises à jour à 1\u{a0}000 flux")
        );
    }

    #[test]
    fn adr_0162_missing_french_text_uses_english() {
        let language = select_language(["fr-CA"], SAMPLE_FILES);
        let text = Localization::new(language, SAMPLE_FILES);
        assert_eq!(
            text.format("shell-inbox-tracks-title", None).as_deref(),
            Some("Pistes")
        );
        assert_eq!(
            text.format("shell-inbox-updates-title", None).as_deref(),
            Some("Updates")
        );
    }

    #[test]
    fn adr_0162_selects_the_first_available_language() {
        for (locales, expected) in [
            (&["fr-CA"][..], Language::FrCa),
            (&["fr_CA"], Language::FrCa),
            (&["fr-Latn-CA"], Language::FrCa),
            (&["de", "fr"], Language::Fr),
            (&["en-US", "fr"], Language::En),
            (&["C"], Language::En),
            (&[], Language::En),
            (&["not a language"], Language::En),
            (&["not a language", "fr"], Language::Fr),
        ] {
            assert_eq!(select_language(locales, SAMPLE_FILES), expected);
        }
    }

    #[test]
    fn adr_0162_repeated_labels_have_the_same_address() {
        let first = label("shell-inbox-tracks-title");
        let second = label("shell-inbox-tracks-title");
        assert_eq!(first, "Tracks");
        assert!(std::ptr::eq(first, second));
    }

    #[test]
    fn adr_0162_all_english_files_parse_and_are_embedded() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/assets/locales/en");
        let mut files = Vec::new();
        for entry in std::fs::read_dir(folder).expect("read the English folder") {
            let path = entry.expect("read a Fluent directory entry").path();
            if path.extension().is_some_and(|extension| extension == "ftl") {
                let text = std::fs::read_to_string(&path).expect("read a Fluent file");
                assert!(
                    FluentResource::try_new(text.clone()).is_ok(),
                    "Correct the Fluent syntax in {}.",
                    path.display()
                );
                files.push(text);
            }
        }
        let mut actual: Vec<_> = files.iter().map(String::as_str).collect();
        actual.sort_unstable();
        let mut embedded = ENGLISH_FILES.to_vec();
        embedded.sort_unstable();
        assert!(actual == embedded, "Update the embedded English file list.");
    }

    #[test]
    fn adr_0162_library_count_messages_have_complete_english_text() {
        for (key, expected) in [
            (
                "library-list-count-releases",
                ["0 releases", "1 releases", "2 releases"],
            ),
            (
                "library-list-count-artists",
                ["0 artists", "1 artists", "2 artists"],
            ),
            (
                "library-list-count-playlists",
                ["0 playlists", "1 playlists", "2 playlists"],
            ),
            (
                "library-list-count-live-items",
                ["0 live items", "1 live items", "2 live items"],
            ),
            (
                "library-list-count-results",
                ["0 results", "1 results", "2 results"],
            ),
            (
                "library-list-count-singles",
                ["0 singles", "1 singles", "2 singles"],
            ),
            (
                "library-list-count-tracks",
                ["0 tracks", "1 tracks", "2 tracks"],
            ),
            (
                "library-list-count-items",
                ["0 items", "1 items", "2 items"],
            ),
            (
                "library-selection-playlist-remove",
                [
                    "Remove 0 from playlist",
                    "Remove 1 from playlist",
                    "Remove 2 from playlist",
                ],
            ),
            (
                "library-selection-playlist-remove-accessible",
                [
                    "Remove 0 tracks from playlist",
                    "Remove 1 track from playlist",
                    "Remove 2 tracks from playlist",
                ],
            ),
            (
                "library-selection-playlist-add",
                [
                    "Add 0 to playlist",
                    "Add 1 to playlist",
                    "Add 2 to playlist",
                ],
            ),
            (
                "library-selection-playlist-move-top-accessible",
                [
                    "Move 0 tracks to top",
                    "Move 1 track to top",
                    "Move 2 tracks to top",
                ],
            ),
            (
                "library-selection-playlist-move-bottom-accessible",
                [
                    "Move 0 tracks to bottom",
                    "Move 1 track to bottom",
                    "Move 2 tracks to bottom",
                ],
            ),
            (
                "library-selection-playlist-remove-library-accessible",
                [
                    "Remove 0 tracks from Library…",
                    "Remove 1 track from Library…",
                    "Remove 2 tracks from Library…",
                ],
            ),
            (
                "library-selection-download-item",
                ["Download 0 items", "Download 1 item", "Download 2 items"],
            ),
            (
                "library-selection-download-track",
                ["Download 0 tracks", "Download 1 track", "Download 2 tracks"],
            ),
            (
                "library-selection-download-release",
                [
                    "Download 0 releases",
                    "Download 1 release",
                    "Download 2 releases",
                ],
            ),
            (
                "library-selection-download-single",
                [
                    "Download 0 singles",
                    "Download 1 single",
                    "Download 2 singles",
                ],
            ),
            (
                "library-selection-add-item",
                [
                    "Add 0 items to playlist",
                    "Add 1 item to playlist",
                    "Add 2 items to playlist",
                ],
            ),
            (
                "library-selection-add-track",
                [
                    "Add 0 tracks to playlist",
                    "Add 1 track to playlist",
                    "Add 2 tracks to playlist",
                ],
            ),
            (
                "library-selection-add-release",
                [
                    "Add 0 releases to playlist",
                    "Add 1 release to playlist",
                    "Add 2 releases to playlist",
                ],
            ),
            (
                "library-selection-add-single",
                [
                    "Add 0 singles to playlist",
                    "Add 1 single to playlist",
                    "Add 2 singles to playlist",
                ],
            ),
            (
                "library-selection-remove-item",
                ["Remove 0 items…", "Remove 1 item…", "Remove 2 items…"],
            ),
            (
                "library-selection-remove-track",
                ["Remove 0 tracks…", "Remove 1 track…", "Remove 2 tracks…"],
            ),
            (
                "library-selection-remove-release",
                [
                    "Remove 0 releases…",
                    "Remove 1 release…",
                    "Remove 2 releases…",
                ],
            ),
            (
                "library-selection-remove-single",
                ["Remove 0 singles…", "Remove 1 single…", "Remove 2 singles…"],
            ),
            (
                "library-selection-selected-item",
                ["0 items selected", "1 item selected", "2 items selected"],
            ),
            (
                "library-selection-selected-track",
                ["0 tracks selected", "1 track selected", "2 tracks selected"],
            ),
            (
                "library-selection-selected-release",
                [
                    "0 releases selected",
                    "1 release selected",
                    "2 releases selected",
                ],
            ),
            (
                "library-selection-selected-single",
                [
                    "0 singles selected",
                    "1 single selected",
                    "2 singles selected",
                ],
            ),
            (
                "library-removal-selection-title-item",
                [
                    "Remove 0 items from the Library?",
                    "Remove 1 item from the Library?",
                    "Remove 2 items from the Library?",
                ],
            ),
            (
                "library-removal-selection-title-track",
                [
                    "Remove 0 tracks from the Library?",
                    "Remove 1 track from the Library?",
                    "Remove 2 tracks from the Library?",
                ],
            ),
            (
                "library-removal-selection-title-release",
                [
                    "Remove 0 releases from the Library?",
                    "Remove 1 release from the Library?",
                    "Remove 2 releases from the Library?",
                ],
            ),
            (
                "library-removal-selection-title-single",
                [
                    "Remove 0 singles from the Library?",
                    "Remove 1 single from the Library?",
                    "Remove 2 singles from the Library?",
                ],
            ),
            (
                "library-group-summary-name",
                [
                    "0 singles · By name",
                    "1 singles · By name",
                    "2 singles · By name",
                ],
            ),
            (
                "library-group-summary-feed",
                [
                    "0 singles · Artist feed",
                    "1 singles · Artist feed",
                    "2 singles · Artist feed",
                ],
            ),
            (
                "library-group-open-all",
                ["All 0 singles", "All 1 singles", "All 2 singles"],
            ),
            (
                "library-group-download",
                [
                    "Download 0 Singles",
                    "Download 1 Single",
                    "Download 2 Singles",
                ],
            ),
            (
                "library-group-download-accessible",
                [
                    "Download the 0 singles that are not in the Library",
                    "Download the 1 single that is not in the Library",
                    "Download the 2 singles that are not in the Library",
                ],
            ),
            (
                "library-group-add-to-playlist-accessible",
                [
                    "Add the 0 singles to a playlist",
                    "Add the 1 singles to a playlist",
                    "Add the 2 singles to a playlist",
                ],
            ),
            (
                "library-window-count-closed",
                ["0 Singles", "1 Singles", "2 Singles"],
            ),
            (
                "library-window-count-open",
                ["0+ Singles", "1+ Singles", "2+ Singles"],
            ),
            (
                "library-window-in-library-count",
                ["0 in library", "1 in library", "2 in library"],
            ),
            (
                "library-release-count-total",
                ["0 releases", "1 release", "2 releases"],
            ),
            (
                "library-release-count-albums",
                ["0 albums", "1 album", "2 albums"],
            ),
            ("library-release-count-eps", ["0 EPs", "1 EP", "2 EPs"]),
            (
                "library-release-count-singles",
                ["0 singles", "1 single", "2 singles"],
            ),
            (
                "library-release-count-playlists",
                ["0 playlists", "1 playlist", "2 playlists"],
            ),
            ("library-release-count-more", ["0 more", "1 more", "2 more"]),
        ] {
            for (count, expected) in expected.into_iter().enumerate() {
                assert_eq!(message(key, &[("count", count.into())]), expected, "{key}");
            }
        }
    }

    #[test]
    fn adr_0162_library_messages_with_counts_and_context_have_complete_english_text() {
        for (key, context, counts, expected) in [
            ("library-removal-track-playlists", &[][..], &["playlists"][..], ["This track is in 0 playlists. Removing it from the library will make it unavailable for playlist playback.", "This track is in 1 playlist. Removing it from the library will make it unavailable for playlist playback.", "This track is in 2 playlists. Removing it from the library will make it unavailable for playlist playback."]),
            ("library-removal-track-cue", &[][..], &["cue"][..], ["The Show cue has 0 cue entries for this track. Removing it from the library makes it unavailable for playback.", "The Show cue has 1 cue entry for this track. Removing it from the library makes it unavailable for playback.", "The Show cue has 2 cue entries for this track. Removing it from the library makes it unavailable for playback."]),
            ("library-removal-track-playlists-and-cue", &[][..], &["cue", "playlists"][..], ["This track is in 0 playlists. The Show cue also has 0 cue entries for this track. Removing it from the library will make it unavailable for playback.", "This track is in 1 playlist. The Show cue also has 1 cue entry for this track. Removing it from the library will make it unavailable for playback.", "This track is in 2 playlists. The Show cue also has 2 cue entries for this track. Removing it from the library will make it unavailable for playback."]),
            ("library-removal-album-cue", &[][..], &["cue"][..], ["0 tracks from this album are in the Show cue. Removing the album makes them unavailable for playback.", "1 track from this album is in the Show cue. Removing the album makes them unavailable for playback.", "2 tracks from this album are in the Show cue. Removing the album makes them unavailable for playback."]),
            ("library-removal-album-playlists", &[][..], &["playlists"][..], ["0 tracks from this album are in playlists. Removing them from the library will make them unavailable for playlist playback.", "1 track from this album is in playlists. Removing it from the library will make it unavailable for playlist playback.", "2 tracks from this album are in playlists. Removing them from the library will make them unavailable for playlist playback."]),
            ("library-removal-album-playlists-and-cue", &[][..], &["cue", "playlists"][..], ["0 tracks from this album are in playlists. 0 tracks from this album are in the Show cue. Removing the album makes them unavailable for playback.", "1 track from this album is in playlists. 1 track from this album is in the Show cue. Removing the album makes them unavailable for playback.", "2 tracks from this album are in playlists. 2 tracks from this album are in the Show cue. Removing the album makes them unavailable for playback."]),
            ("library-removal-report-item", &[("failures", "Side B (busy)")][..], &["removed", "total"][..], ["The app removed 0 of 0 items. It could not remove: Side B (busy).", "The app removed 1 of 1 item. It could not remove: Side B (busy).", "The app removed 2 of 2 items. It could not remove: Side B (busy)."]),
            ("library-removal-report-track", &[("failures", "Side B (busy)")][..], &["removed", "total"][..], ["The app removed 0 of 0 tracks. It could not remove: Side B (busy).", "The app removed 1 of 1 track. It could not remove: Side B (busy).", "The app removed 2 of 2 tracks. It could not remove: Side B (busy)."]),
            ("library-removal-report-release", &[("failures", "Side B (busy)")][..], &["removed", "total"][..], ["The app removed 0 of 0 releases. It could not remove: Side B (busy).", "The app removed 1 of 1 release. It could not remove: Side B (busy).", "The app removed 2 of 2 releases. It could not remove: Side B (busy)."]),
            ("library-removal-report-single", &[("failures", "Side B (busy)")][..], &["removed", "total"][..], ["The app removed 0 of 0 singles. It could not remove: Side B (busy).", "The app removed 1 of 1 single. It could not remove: Side B (busy).", "The app removed 2 of 2 singles. It could not remove: Side B (busy)."]),
            ("library-index-singles-more-errors", &[("error", "connection refused")][..], &["count"][..], ["connection refused. The requests for 0 more feeds also failed", "connection refused. The request for 1 more feed also failed", "connection refused. The requests for 2 more feeds also failed"]),
            ("library-group-row-name-accessible", &[("artist", "Night Act"), ("state", "Downloaded")][..], &["count"][..], ["Night Act, 0 singles, Downloaded, By name", "Night Act, 1 singles, Downloaded, By name", "Night Act, 2 singles, Downloaded, By name"]),
            ("library-group-row-feed-accessible", &[("artist", "Night Act"), ("state", "Downloaded")][..], &["count"][..], ["Night Act, 0 singles, Downloaded, Artist feed", "Night Act, 1 singles, Downloaded, Artist feed", "Night Act, 2 singles, Downloaded, Artist feed"]),
            ("library-group-open-all-accessible", &[("artist", "Night Act")][..], &["count"][..], ["Open all 0 singles by Night Act", "Open all 1 singles by Night Act", "Open all 2 singles by Night Act"]),
            ("library-download-count", &[][..], &["downloaded", "total"][..], ["0 of 0", "1 of 1", "2 of 2"]),
            ("library-download-partial-accessible", &[][..], &["downloaded", "total"][..], ["Partly downloaded, 0 of 0", "Partly downloaded, 1 of 1", "Partly downloaded, 2 of 2"]),
            ("library-artist-group-count", &[("heading", "Stated artists")][..], &["count"][..], ["Stated artists · 0", "Stated artists · 1", "Stated artists · 2"]),
            ("library-window-closed-accessible", &[("dates", "Oct 8 to Oct 20"), ("status", "partial"), ("title", "Night Drive")][..], &["count", "inLibrary"][..], ["Night Drive: 0 singles, Oct 8 to Oct 20, New, 0 in library", "Night Drive: 1 singles, Oct 8 to Oct 20, New, 1 in library", "Night Drive: 2 singles, Oct 8 to Oct 20, New, 2 in library"]),
            ("library-window-open-accessible", &[("dates", "Oct 8 to Oct 20"), ("status", "partial"), ("title", "Night Drive")][..], &["count", "inLibrary"][..], ["Night Drive: 0 or more singles, Oct 8 to Oct 20, New, 0 in library", "Night Drive: 1 or more singles, Oct 8 to Oct 20, New, 1 in library", "Night Drive: 2 or more singles, Oct 8 to Oct 20, New, 2 in library"]),
            ("library-window-page-title", &[("artist", "Night Act")][..], &["count"][..], ["Night Act · 0 singles", "Night Act · 1 single", "Night Act · 2 singles"]),
        ] {
            for (count, expected) in expected.into_iter().enumerate() {
                let values: Vec<_> = context
                    .iter()
                    .map(|&(name, text)| (name, text.into()))
                    .chain(counts.iter().map(|&name| (name, count.into())))
                    .collect();
                assert_eq!(message(key, &values), expected, "{key}");
            }
        }
    }

    #[test]
    fn adr_0162_library_messages_replace_joined_text() {
        for (key, values, expected) in [
            (
                "library-sort-reverse-accessible",
                &[("sort", "Newest")][..],
                "Reverse, now Newest",
            ),
            (
                "library-list-sort-releases-accessible",
                &[("sort", "Newest"), ("status", "current")][..],
                "Sort releases by Newest, current sort",
            ),
            (
                "library-list-sort-artists-accessible",
                &[("sort", "Newest"), ("status", "current")][..],
                "Sort artists by Newest, current sort",
            ),
            (
                "library-list-sort-playlists-accessible",
                &[("sort", "Newest"), ("status", "current")][..],
                "Sort playlists by Newest, current sort",
            ),
            (
                "library-list-sort-live-items-accessible",
                &[("sort", "Newest"), ("status", "current")][..],
                "Sort live items by Newest, current sort",
            ),
            (
                "library-list-sort-results-accessible",
                &[("sort", "Newest"), ("status", "current")][..],
                "Sort results by Newest, current sort",
            ),
            (
                "library-list-sort-singles-accessible",
                &[("sort", "Newest"), ("status", "current")][..],
                "Sort singles by Newest, current sort",
            ),
            (
                "library-list-sort-tracks-accessible",
                &[("sort", "Newest"), ("status", "current")][..],
                "Sort tracks by Newest, current sort",
            ),
            (
                "library-list-sort-items-accessible",
                &[("sort", "Newest"), ("status", "current")][..],
                "Sort items by Newest, current sort",
            ),
            (
                "library-removal-failed-item",
                &[("error", "connection refused"), ("title", "Night Drive")][..],
                "Night Drive (connection refused)",
            ),
            (
                "library-index-recent-error-detail",
                &[
                    ("error", "connection refused"),
                    ("request", "GET /v1/feeds/recent"),
                    ("summary", "The list request failed"),
                ][..],
                "The list request failed. GET /v1/feeds/recent: connection refused",
            ),
            (
                "library-index-request-error",
                &[
                    ("error", "connection refused"),
                    ("request", "GET /v1/feeds/recent"),
                ][..],
                "GET /v1/feeds/recent: connection refused",
            ),
            (
                "library-group-matched-row",
                &[("text", "Night Act")][..],
                "Night Act · Matched by name",
            ),
            (
                "library-group-matched-row-accessible",
                &[("text", "Night Act")][..],
                "Night Act, Matched by name",
            ),
            (
                "library-group-title",
                &[("artist", "Night Act")][..],
                "Singles by Night Act",
            ),
            (
                "library-release-menu-download-album-accessible",
                &[("title", "Night Drive")][..],
                "Download the album Night Drive",
            ),
            (
                "library-release-menu-download-ep-accessible",
                &[("title", "Night Drive")][..],
                "Download the EP Night Drive",
            ),
            (
                "library-release-menu-download-single-accessible",
                &[("title", "Night Drive")][..],
                "Download the single Night Drive",
            ),
            (
                "library-release-menu-add-album-accessible",
                &[("title", "Night Drive")][..],
                "Add the album Night Drive to a playlist",
            ),
            (
                "library-release-menu-add-ep-accessible",
                &[("title", "Night Drive")][..],
                "Add the EP Night Drive to a playlist",
            ),
            (
                "library-release-menu-add-single-accessible",
                &[("title", "Night Drive")][..],
                "Add the single Night Drive to a playlist",
            ),
            (
                "library-release-menu-remove-album-accessible",
                &[("title", "Night Drive")][..],
                "Remove the album Night Drive from the Library…",
            ),
            (
                "library-release-menu-remove-ep-accessible",
                &[("title", "Night Drive")][..],
                "Remove the EP Night Drive from the Library…",
            ),
            (
                "library-release-menu-remove-single-accessible",
                &[("title", "Night Drive")][..],
                "Remove the single Night Drive from the Library…",
            ),
            (
                "library-release-menu-more-accessible",
                &[("title", "Night Drive")][..],
                "More actions for Night Drive",
            ),
            (
                "library-download-titled-accessible",
                &[("state", "Downloaded"), ("title", "Night Drive")][..],
                "Downloaded, Night Drive",
            ),
            (
                "library-window-date-span",
                &[("from", "Oct 8"), ("to", "Oct 20")][..],
                "Oct 8 to Oct 20",
            ),
            (
                "library-artist-row-by-name-accessible",
                &[("name", "Night Act")][..],
                "Artist: Night Act, by name",
            ),
            (
                "library-artist-row-accessible",
                &[("name", "Night Act")][..],
                "Artist: Night Act",
            ),
            (
                "library-artist-row-inferred-accessible",
                &[("name", "Night Act")][..],
                "Artist · role from the release: Night Act",
            ),
            (
                "library-release-row-accessible",
                &[("title", "Night Drive")][..],
                "Release: Night Drive",
            ),
            (
                "library-row-select-accessible",
                &[("title", "Night Drive")][..],
                "Select Night Drive",
            ),
            (
                "library-row-select-mixed-accessible",
                &[("title", "Night Drive")][..],
                "Night Drive, some singles selected",
            ),
            (
                "library-release-section-open-accessible",
                &[("title", "Night Drive")][..],
                "Open release page of Night Drive",
            ),
            (
                "library-removal-selection-referring-playlists",
                &[("playlists", "First, Second")][..],
                "In: First, Second",
            ),
            (
                "library-my-playlist-row-accessible",
                &[("name", "Night Act")][..],
                "Playlist: Night Act",
            ),
            (
                "library-artist-group-show-more-accessible",
                &[("heading", "Stated artists")][..],
                "Show more: Stated artists",
            ),
        ] {
            let values: Vec<_> = values
                .iter()
                .map(|&(name, text)| (name, text.into()))
                .collect();
            assert_eq!(message(key, &values), expected, "{key}");
        }
    }

    #[test]
    fn adr_0162_removal_messages_select_each_count_independently() {
        for (key, playlists, cue, expected) in [
            ("library-removal-track-playlists-and-cue", 1, 2, "This track is in 1 playlist. The Show cue also has 2 cue entries for this track. Removing it from the library will make it unavailable for playback."),
            ("library-removal-track-playlists-and-cue", 2, 1, "This track is in 2 playlists. The Show cue also has 1 cue entry for this track. Removing it from the library will make it unavailable for playback."),
            ("library-removal-album-playlists-and-cue", 1, 2, "1 track from this album is in playlists. 2 tracks from this album are in the Show cue. Removing the album makes them unavailable for playback."),
            ("library-removal-album-playlists-and-cue", 2, 1, "2 tracks from this album are in playlists. 1 track from this album is in the Show cue. Removing the album makes them unavailable for playback."),
        ] {
            assert_eq!(
                message(key, &[("playlists", playlists.into()), ("cue", cue.into())]),
                expected
            );
        }
    }
}
