//! The role words of a named feed link (ADR 0085 Decision 3).
//!
//! [ADR 0082 task 003](../../docs/tasks/archive/adr-0082-task-003-release-page-named-feeds.md)
//! adds this module for the role row of a release page. The
//! [ADR 0084 phase plan](../../docs/plans/adr-0084-music-column-browser-phase-plan.md)
//! packet 008 uses it for the "As <roles>" headings and the "Role not
//! confirmed" rows of a feed page.
//!
//! The nine known roles are [`KnownRole`] of the crate `musicindex-publisher`
//! (musicindex ADR 0097 R-ROLE-1 and R-ROLE-3).
//! A text that tells what one source states shows each other word as RSS
//! text (R-ROLE-5 item 3). "label" and "recordLabel" are two different
//! words.

#![warn(clippy::pedantic)]

use crate::localization::{self, label, message};
use crate::views::ContributorView;
use musicindex_language::{credit_roles, Language};
use musicindex_publisher::roles::{normalized_role_values, rel_roles, rel_set};

pub(crate) use musicindex_publisher::roles::KnownRole;

fn nonempty(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

/// Gives the shown name of a credit role in `language` (musicindex ADR 0162 R-LANG-10).
///
/// Use the name only as shown text. A row key, a tag and a stored value keep
/// the feed role. The result is `None` when the credit has no role.
#[must_use]
pub(crate) fn credit_role_name(
    contributor: &ContributorView,
    language: Language,
) -> Option<String> {
    nonempty(contributor.role.as_deref())
        .map(|role| credit_roles::role_name(role, contributor.group_name.as_deref(), language))
}

/// The separator between two roles of a type label (musicindex ADR 0102
/// R-WORD-7 item 1): a space, the middle dot and a space.
const ROLE_SEPARATOR: &str = " \u{b7} ";

/// The known roles of a link role that the node normalized, each one time, in
/// the sequence of musicindex ADR 0097 R-ROLE-1. The function ignores each
/// other role. `normalized_role_values` owns the division (Stophammer ADR
/// 0049 §6). Use [`rel_known_roles`] for a raw `rel`.
#[must_use]
pub(crate) fn known_roles(role_set: Option<&str>) -> Vec<KnownRole> {
    musicindex_publisher::roles::known_roles(&normalized_role_values(role_set.unwrap_or_default()))
}

/// The known roles of the raw `rel` of one feed, as [`known_roles`] gives
/// them. `rel_set` owns the division: a comma list, or a white space list
/// when the value has no comma (Stophammer ADR 0049 §6).
#[must_use]
pub(crate) fn rel_known_roles(rel: Option<&str>) -> Vec<KnownRole> {
    musicindex_publisher::roles::known_roles(&rel_set(rel.unwrap_or_default()))
}

/// Joins `roles` into a type label with " \u{b7} ": "Artist \u{b7} Label".
/// Each word has a capital first letter. The caller gives the roles in
/// sequence.
#[must_use]
pub(crate) fn type_label(roles: &[KnownRole]) -> String {
    roles
        .iter()
        .map(|role| role.screen_word(localization::language()))
        .collect::<Vec<_>>()
        .join(ROLE_SEPARATOR)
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
    let args = [
        ("feed", feed_title.into()),
        ("feedRoles", side_text(feed_rel).into()),
        ("albumRoles", side_text(album_rel).into()),
    ];
    if nonempty(feed_rel).is_none() && nonempty(album_rel).is_some() {
        message("item-feed-roles-album-first", &args)
    } else {
        message("item-feed-roles-feed-first", &args)
    }
}

/// The text of one side of [`stated_sides_text`]. The known roles come
/// first, in the sequence of the feed, then the unknown roles in one
/// `rel="…"`. A side with no role gives "no role". The unknown roles have
/// commas between them when one of them holds a space, as in a raw `rel`
/// (Stophammer ADR 0049 §6).
fn side_text(rel: Option<&str>) -> String {
    let (mut parts, unknown): (Vec<String>, Vec<String>) = rel_roles(rel.unwrap_or_default())
        .into_iter()
        .partition(|role| KnownRole::from_word(role).is_some());
    if !unknown.is_empty() {
        let separator = if unknown.iter().any(|role| role.contains(' ')) {
            ", "
        } else {
            " "
        };
        parts.push(format!("rel=\"{}\"", unknown.join(separator)));
    }
    if parts.is_empty() {
        label("item-feed-role-unstated").to_owned()
    } else {
        parts.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Musicindex ADR 0162 R-LANG-10: the reader language gives the name, the
    /// feed group selects "Editor", and an unlisted role keeps its feed text.
    #[test]
    fn adr_0162_r_lang_10_a_credit_role_uses_the_reader_language() {
        let name = |role: Option<&str>, group: Option<&str>, language| {
            let contributor = ContributorView {
                role: role.map(str::to_owned),
                group_name: group.map(str::to_owned),
                ..ContributorView::default()
            };
            credit_role_name(&contributor, language)
        };
        let (en, fr) = (Language::En, Language::Fr);

        assert_eq!(
            name(Some("vocalist"), None, en).as_deref(),
            Some("Vocalist")
        );
        let writing = name(Some("editor"), Some("writing"), fr);
        let video = name(Some("editor"), Some("video post-production"), fr);
        assert_eq!(video.as_deref(), Some("Monteur"));
        assert_ne!(writing, video);
        // Stophammer keeps the group as the feed writes it, for example with hyphens.
        assert_eq!(
            name(Some("editor"), Some("video-post-production"), fr),
            video
        );
        assert_eq!(name(Some("editor"), None, fr), writing);
        assert_eq!(
            name(Some("Guitar"), Some("music"), fr).as_deref(),
            Some("Guitar")
        );
        assert_eq!(name(Some("  "), Some("music"), fr), None);
        assert_eq!(name(None, None, fr), None);
    }

    /// R85-3-10: `role_list_text` gives "label", "label and producer" and
    /// "distributor, label and producer".
    #[test]
    fn adr_0085_named_feeds_role_list_text_joins_with_and() {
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

    /// Stophammer ADR 0049 §6: the node joins the roles of a link with ", ",
    /// and a role can hold a space. A link role with no comma is one role.
    #[test]
    fn adr_0126_a_link_role_divides_only_at_commas() {
        assert!(known_roles(Some("record label")).is_empty());
        assert!(known_roles(Some("artist label, zine")).is_empty());
        assert_eq!(
            known_roles(Some("label, record label")),
            vec![KnownRole::Label]
        );
    }

    /// Stophammer ADR 0049 §6: a raw `rel` with no comma is a white space
    /// list, and a raw `rel` with a comma is a comma list.
    #[test]
    fn adr_0126_a_raw_rel_reads_the_two_forms() {
        assert_eq!(
            rel_known_roles(Some("artist label")),
            vec![KnownRole::Artist, KnownRole::Label]
        );
        assert!(rel_known_roles(Some("record label, zine")).is_empty());
        assert_eq!(
            rel_known_roles(Some("Record Label")),
            vec![KnownRole::Label]
        );
        assert!(rel_known_roles(None).is_empty());
    }

    /// Stophammer ADR 0049 §6 and musicindex ADR 0097 R-ROLE-5 items 3 and
    /// 4: the text of a side shows each role of a raw `rel` in the letter
    /// case of the feed.
    #[test]
    fn adr_0126_the_text_of_a_side_reads_the_two_rel_forms() {
        for (rel, text) in [
            ("artist label", "artist, label"),
            ("record label, zine", "rel=\"record label, zine\""),
            ("Record Label", "Label, rel=\"Record\""),
        ] {
            assert_eq!(
                stated_sides_text("A Feed", Some(rel), None),
                format!("A Feed: {text} \u{b7} the album: no role")
            );
        }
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
