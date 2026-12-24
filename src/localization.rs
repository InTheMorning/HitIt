//! HitIt labels and messages (musicindex ADR 0162).

use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};

use fluent_bundle::{concurrent::FluentBundle, FluentArgs, FluentResource, FluentValue};
use icu_locale_core::{subtags::region, Locale};
use musicindex_language::Language;

const ENGLISH_FILES: &[&str] = &[include_str!("assets/locales/en/shell.ftl")];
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
}
