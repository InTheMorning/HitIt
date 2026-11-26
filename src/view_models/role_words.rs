//! The role words of a named feed link (ADR 0085 Decision 3).
//!
//! [ADR 0082 task 003](../../docs/tasks/archive/adr-0082-task-003-release-page-named-feeds.md)
//! adds this module for the role row of a release page. The
//! [ADR 0084 phase plan](../../docs/plans/adr-0084-music-column-browser-phase-plan.md)
//! packet 008 uses it for the "As <roles>" headings and the "Role not
//! confirmed" rows of a feed page.
//!
//! The nine known roles are [`KnownRole`] (musicindex ADR 0097 R-ROLE-1 and
//! R-ROLE-3).
//! A text that tells what one source states shows each other word as RSS
//! text (R-ROLE-5 item 3). "label" and "recordLabel" are two different
//! words.

#![warn(clippy::pedantic)]

use crate::view_models::publisher_page::PublisherPageVm;

/// The separator between the two sides of a stated-sides text.
pub(crate) const SIDE_SEPARATOR: &str = " \u{b7} ";
/// The label of the album side of a stated-sides text.
pub(crate) const ALBUM_SIDE_LABEL: &str = "the album";
/// The word a stated-sides side shows when it states no role.
const NO_ROLE_LABEL: &str = "no role";

fn nonempty(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

/// Splits `role_set` at `,`, trims each item and drops each empty item. It
/// keeps the case of the feed. It removes an exact duplicate. It sorts by
/// the lowercase word, then by the word.
#[must_use]
pub(crate) fn role_words(role_set: Option<&str>) -> Vec<String> {
    let Some(role_set) = role_set else {
        return Vec::new();
    };
    let mut words: Vec<String> = role_set
        .split(',')
        .map(str::trim)
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect();
    words.sort_by(|a, b| {
        a.to_lowercase()
            .cmp(&b.to_lowercase())
            .then_with(|| a.cmp(b))
    });
    words.dedup();
    words
}

/// The separator between two roles of a type label (musicindex ADR 0102
/// R-WORD-7 item 1): a space, the middle dot and a space.
const ROLE_SEPARATOR: &str = " \u{b7} ";

/// One of the nine known roles (musicindex ADR 0097 R-ROLE-1 item 2). The
/// variants are in the sequence of R-ROLE-1 item 1, so the derived order is
/// the sequence of a type label.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(crate) enum KnownRole {
    Artist,
    Label,
    Hosting,
    Curator,
    Producer,
    Host,
    Author,
    Network,
    Sponsor,
}

impl KnownRole {
    /// The known role of one role word. The compare ignores capital letters.
    /// Another word gives `None`.
    #[must_use]
    pub(crate) fn from_word(word: &str) -> Option<Self> {
        let word = word.trim();
        [
            Self::Artist,
            Self::Label,
            Self::Hosting,
            Self::Curator,
            Self::Producer,
            Self::Host,
            Self::Author,
            Self::Network,
            Self::Sponsor,
        ]
        .into_iter()
        .find(|role| word.eq_ignore_ascii_case(role.word()))
    }

    /// The word of this role with lowercase letters, as in the RSS text.
    #[must_use]
    pub(crate) const fn word(self) -> &'static str {
        match self {
            Self::Artist => "artist",
            Self::Label => "label",
            Self::Hosting => "hosting",
            Self::Curator => "curator",
            Self::Producer => "producer",
            Self::Host => "host",
            Self::Author => "author",
            Self::Network => "network",
            Self::Sponsor => "sponsor",
        }
    }

    /// The screen word of this role, with a capital first letter (musicindex
    /// ADR 0097 R-WORD-15). The role `hosting` shows as "Publisher". A text
    /// that tells what one source states shows the RSS word of [`Self::word`].
    #[must_use]
    pub(crate) const fn screen_word(self) -> &'static str {
        match self {
            Self::Artist => "Artist",
            Self::Label => "Label",
            Self::Hosting => PublisherPageVm::FRAME_TITLE_PUBLISHER,
            Self::Curator => "Curator",
            Self::Producer => "Producer",
            Self::Host => "Host",
            Self::Author => "Author",
            Self::Network => "Network",
            Self::Sponsor => "Sponsor",
        }
    }
}

/// The known roles of `role_set`, each one time, in the sequence of
/// musicindex ADR 0097 R-ROLE-1. The function ignores each other word.
#[must_use]
pub(crate) fn known_roles(role_set: Option<&str>) -> Vec<KnownRole> {
    let mut roles: Vec<KnownRole> = role_set
        .unwrap_or_default()
        .split(',')
        .filter_map(KnownRole::from_word)
        .collect();
    roles.sort();
    roles.dedup();
    roles
}

/// Joins `roles` into a type label with " \u{b7} ": "Artist \u{b7} Label".
/// Each word has a capital first letter. The caller gives the roles in
/// sequence.
#[must_use]
pub(crate) fn type_label(roles: &[KnownRole]) -> String {
    roles
        .iter()
        .map(|role| role.screen_word())
        .collect::<Vec<_>>()
        .join(ROLE_SEPARATOR)
}

/// The role word that confirms an artist link (ADR 0085 Decisions 2 and
/// 6).
const ARTIST_ROLE: &str = "artist";

/// Tells if `role_set`'s role words contain `artist`, without case (ADR
/// 0085 Decisions 2 and 6). `named_feeds::select_artist_feed` and the feed
/// page level and frame title share this one test.
#[must_use]
pub(crate) fn role_contains_artist(role_set: Option<&str>) -> bool {
    role_words(role_set)
        .iter()
        .any(|word| word.eq_ignore_ascii_case(ARTIST_ROLE))
}

/// The role word that confirms a label link (ADR 0080 Decision 3).
const LABEL_ROLE: &str = "label";

/// Tells if `role_set`'s role words contain `label`, without case (ADR 0080
/// Decision 3). Another word, such as `recordLabel`, does not match.
#[must_use]
pub(crate) fn role_contains_label(role_set: Option<&str>) -> bool {
    role_words(role_set)
        .iter()
        .any(|word| word.eq_ignore_ascii_case(LABEL_ROLE))
}

/// Joins `words`: "label", "label and producer", "distributor, label and
/// producer".
#[must_use]
pub(crate) fn role_list_text(words: &[String]) -> String {
    match words {
        [] => String::new(),
        [only] => only.clone(),
        _ => {
            let (last, rest) = words.split_last().expect("words is not empty");
            format!("{} and {last}", rest.join(", "))
        }
    }
}

/// Writes the first letter of `text` with a capital letter: "Label and
/// producer".
#[must_use]
pub(crate) fn capitalize_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

/// The text of each side of a named feed link, by title (ADR 0085 Decision
/// 3). The side that states a role comes first. When both sides state a
/// role, the feed side comes first. A side with no role gives "no role".
///
/// A known word stays a role word. The unknown words of one side show as
/// RSS text in one `rel="…"` (musicindex ADR 0097 R-ROLE-5 items 3 and 4).
///
/// Examples: "Sir Libre Records: label \u{b7} the album: rel=\"recordLabel\""
/// and "The album: label \u{b7} Sir Libre Records: no role".
#[must_use]
pub(crate) fn stated_sides_text(
    feed_title: &str,
    feed_rel: Option<&str>,
    album_rel: Option<&str>,
) -> String {
    let feed_part = format!("{feed_title}: {}", side_text(feed_rel));
    let album_part = format!("{ALBUM_SIDE_LABEL}: {}", side_text(album_rel));
    // Only the album label gets a capital letter when it comes first. The
    // feed title keeps the case that the feed states.
    if nonempty(feed_rel).is_none() && nonempty(album_rel).is_some() {
        format!(
            "{}{SIDE_SEPARATOR}{feed_part}",
            capitalize_first(&album_part)
        )
    } else {
        format!("{feed_part}{SIDE_SEPARATOR}{album_part}")
    }
}

/// The text of one side of [`stated_sides_text`]. The known words come
/// first, in the sequence of the feed, then the unknown words in one
/// `rel="…"`. A side with no word gives "no role".
fn side_text(rel: Option<&str>) -> String {
    let (known, unknown): (Vec<&str>, Vec<&str>) = rel
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|word| !word.is_empty())
        .partition(|word| KnownRole::from_word(word).is_some());
    let mut parts: Vec<String> = known.into_iter().map(str::to_owned).collect();
    if !unknown.is_empty() {
        parts.push(format!("rel=\"{}\"", unknown.join(" ")));
    }
    if parts.is_empty() {
        NO_ROLE_LABEL.to_owned()
    } else {
        parts.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// R85-8-01: `role_contains_artist` finds "artist" without case, and
    /// keeps "label" and "recordLabel" (not "artist") out.
    #[test]
    fn adr_0085_feed_page_role_contains_artist_reads_without_case() {
        assert!(role_contains_artist(Some("artist, producer")));
        assert!(role_contains_artist(Some("Producer, ARTIST")));
        assert!(!role_contains_artist(Some("label")));
        assert!(!role_contains_artist(Some("label, recordLabel")));
        assert!(!role_contains_artist(None));
    }

    /// R85-3-10: `role_words` keeps the feed case, removes an exact
    /// duplicate and sorts. "label" and "recordLabel" stay two words.
    /// `role_list_text` gives "label", "label and producer" and
    /// "distributor, label and producer".
    #[test]
    fn adr_0085_named_feeds_role_words_keeps_case_and_sorts() {
        assert_eq!(
            role_words(Some("Producer, label, producer, Label")),
            vec![
                "Label".to_owned(),
                "label".to_owned(),
                "Producer".to_owned(),
                "producer".to_owned(),
            ]
        );
        assert_eq!(
            role_words(Some("label, recordLabel")),
            vec!["label".to_owned(), "recordLabel".to_owned()]
        );
        assert_eq!(
            role_words(Some(" label , , producer ")),
            vec!["label".to_owned(), "producer".to_owned()]
        );
        assert_eq!(role_words(None), Vec::<String>::new());

        assert_eq!(role_list_text(&["label".to_owned()]), "label");
        assert_eq!(
            role_list_text(&["label".to_owned(), "producer".to_owned()]),
            "label and producer"
        );
        assert_eq!(
            role_list_text(&[
                "distributor".to_owned(),
                "label".to_owned(),
                "producer".to_owned()
            ]),
            "distributor, label and producer"
        );
        assert_eq!(role_list_text(&[]), "");
    }

    /// R85-3-10: `capitalize_first` writes the first letter with a capital
    /// letter.
    #[test]
    fn adr_0085_named_feeds_capitalize_first_writes_one_capital_letter() {
        assert_eq!(capitalize_first("label and producer"), "Label and producer");
        assert_eq!(capitalize_first(""), "");
    }

    /// R85-3-11 and musicindex ADR 0097 R-ROLE-5 items 3 and 4:
    /// `stated_sides_text` gives "Sir Libre Records: label \u{b7} the album:
    /// rel=\"recordLabel\"" and "The album: label \u{b7} Sir Libre Records:
    /// no role". A known word stays a role word, and the unknown words of a
    /// side show in one `rel="…"`.
    #[test]
    fn adr_0085_named_feeds_stated_sides_text_names_each_side() {
        assert_eq!(
            stated_sides_text("Sir Libre Records", Some("label"), Some("recordLabel")),
            "Sir Libre Records: label \u{b7} the album: rel=\"recordLabel\"",
            "musicindex ADR 0097 R-ROLE-5 item 4: an unknown word shows as RSS text"
        );
        assert_eq!(
            stated_sides_text(
                "Sir Libre Records",
                Some("label, recordLabel, fooBar"),
                Some("Producer")
            ),
            "Sir Libre Records: label, rel=\"recordLabel fooBar\" \u{b7} the album: Producer"
        );
        assert_eq!(
            stated_sides_text("Sir Libre Records", None, Some("label")),
            "The album: label \u{b7} Sir Libre Records: no role"
        );
    }

    /// R85-3-11: a feed title keeps the case that the feed states. Only the
    /// album label gets a capital letter, when it comes first.
    #[test]
    fn adr_0085_named_feeds_stated_sides_text_keeps_the_feed_title_case() {
        assert_eq!(
            stated_sides_text("heyCitizen", Some("label"), None),
            "heyCitizen: label \u{b7} the album: no role"
        );
        assert_eq!(
            stated_sides_text("heyCitizen", None, Some("label")),
            "The album: label \u{b7} heyCitizen: no role"
        );
    }

    /// ADR 0085 Decision 7 and musicindex ADR 0102 R-WORD-7: `known_roles`
    /// ignores capital letters, drops unknown words and gives the sequence
    /// of R-ROLE-1.
    #[test]
    fn adr_0085_decision_7_known_roles_follow_the_sequence_without_case() {
        assert_eq!(known_roles(Some("LABEL")), vec![KnownRole::Label]);
        assert_eq!(known_roles(Some("Label")), known_roles(Some("label")));
        assert_eq!(
            known_roles(Some(
                "sponsor, Host, recordLabel, producer, ARTIST, label, label"
            )),
            vec![
                KnownRole::Artist,
                KnownRole::Label,
                KnownRole::Producer,
                KnownRole::Host,
                KnownRole::Sponsor,
            ]
        );
        assert!(known_roles(Some("recordLabel, distributor")).is_empty());
        assert!(known_roles(None).is_empty());
    }

    /// Musicindex ADR 0102 R-WORD-7 item 1: `type_label` joins the roles
    /// with " \u{b7} " and gives each word a capital first letter.
    #[test]
    fn adr_0085_decision_7_type_label_joins_roles_with_a_dot() {
        assert_eq!(
            type_label(&known_roles(Some("producer, label, artist"))),
            "Artist \u{b7} Label \u{b7} Producer"
        );
        assert_eq!(type_label(&[KnownRole::Label]), "Label");
        // Musicindex ADR 0097 R-WORD-15 item 1: the role hosting shows as
        // "Publisher". The RSS word stays `hosting`.
        assert_eq!(
            type_label(&known_roles(Some("hosting, label"))),
            "Label \u{b7} Publisher"
        );
        assert_eq!(KnownRole::Hosting.word(), "hosting");
        assert_eq!(type_label(&[]), "");
    }
}
