//! HitIt labels and messages (musicindex ADR 0162).

use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};

use fluent_bundle::{concurrent::FluentBundle, FluentArgs, FluentResource, FluentValue};
use unic_langid::LanguageIdentifier;

const ENGLISH_FILES: &[&str] = &[include_str!("assets/locales/en/shell.ftl")];
const LANGUAGE_FILES: &[(&str, &[&str])] = &[("en", ENGLISH_FILES)];
const UNAVAILABLE: &str = "Text not available";

type Bundle = FluentBundle<FluentResource>;

static TEXT: LazyLock<Localization> = LazyLock::new(|| {
    let language = if cfg!(test) {
        english()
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

fn english() -> LanguageIdentifier {
    "en".parse().expect("en is a language tag")
}

fn select_language(
    locales: impl IntoIterator<Item = impl AsRef<str>>,
    files: &[(&str, &[&str])],
) -> LanguageIdentifier {
    locales
        .into_iter()
        .filter_map(|locale| locale.as_ref().parse::<LanguageIdentifier>().ok())
        .map(|locale| LanguageIdentifier::from_parts(locale.language, None, None, &[]))
        .find(|locale| {
            files
                .iter()
                .any(|(tag, _)| *tag == locale.language.as_str())
        })
        .unwrap_or_else(english)
}

struct Localization {
    selected: Option<Bundle>,
    english: Bundle,
}

impl Localization {
    fn new(language: LanguageIdentifier, files: &[(&str, &[&str])]) -> Self {
        let selected = if language == english() {
            None
        } else {
            let sources = files
                .iter()
                .find(|(tag, _)| *tag == language.language.as_str())
                .expect("the selected language has files")
                .1;
            Some(build_bundle(language, sources))
        };
        Self {
            selected,
            english: build_bundle(english(), ENGLISH_FILES),
        }
    }

    fn format(&self, key: &str, args: Option<&FluentArgs<'_>>) -> Option<String> {
        self.selected
            .as_ref()
            .and_then(|bundle| format_text(bundle, key, args))
            .or_else(|| format_text(&self.english, key, args))
    }
}

fn build_bundle(language: LanguageIdentifier, sources: &[&str]) -> Bundle {
    let mut bundle = Bundle::new_concurrent(vec![language]);
    bundle.set_use_isolating(false);
    // Call `set_formatter` here in part 2.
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
        ("fr", &["shell-inbox-tracks-title = Pistes"]),
    ];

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
    fn adr_0162_selects_the_first_available_base_language() {
        for (locales, expected) in [
            (&["fr-CA"][..], "fr"),
            (&["de", "fr"], "fr"),
            (&["en-US", "fr"], "en"),
            (&["C"], "en"),
            (&[], "en"),
            (&["not a language"], "en"),
            (&["not a language", "fr"], "fr"),
        ] {
            assert_eq!(
                select_language(locales, SAMPLE_FILES).language.as_str(),
                expected
            );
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
