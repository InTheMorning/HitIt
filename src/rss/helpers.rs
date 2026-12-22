use rss::extension::{Extension, ExtensionMap};
use serde_json::{json, Value as JsonValue};

use crate::metadata::source_text_missing;

pub fn find_ext<'a>(exts: &'a ExtensionMap, ns: &str, name: &str) -> Option<&'a Extension> {
    exts.get(ns)?.get(name)?.first()
}

pub fn find_ext_text(exts: &ExtensionMap, ns: &str, name: &str) -> Option<String> {
    find_ext(exts, ns, name)?.value.clone()
}

pub fn find_ext_attr(exts: &ExtensionMap, ns: &str, name: &str, attr: &str) -> Option<String> {
    find_ext(exts, ns, name)?.attrs.get(attr).cloned()
}

/// ADR 0075 amendment of 2026-11-04: a `podcast:image` is artwork when it has
/// no `purpose`, or when its `purpose` holds the word `artwork`.
pub fn purpose_marks_artwork(purpose: Option<&str>) -> bool {
    match purpose.map(str::trim) {
        None | Some("") => true,
        Some(purpose) => purpose
            .split_whitespace()
            .any(|word| word.eq_ignore_ascii_case("artwork")),
    }
}

/// The `href` of the first artwork `podcast:image` of one owner (ADR 0080 packet 008).
pub fn first_artwork_podcast_image(exts: &ExtensionMap) -> Option<String> {
    exts.get("podcast")?
        .get("image")?
        .iter()
        .filter(|image| purpose_marks_artwork(image.attrs.get("purpose").map(String::as_str)))
        .find_map(|image| clean_text(image.attrs.get("href").map(String::as_str)))
}

/// The track number of one item: `podcast:episode`, then `itunes:episode`
/// (ADR 0080 packet 008). A value that is not a number gives way to the next one.
pub fn pick_track_number<T: std::str::FromStr>(
    podcast_episode: Option<&str>,
    itunes_episode: Option<&str>,
) -> Option<T> {
    [podcast_episode, itunes_episode]
        .into_iter()
        .flatten()
        .find_map(|value| value.trim().parse().ok())
}

pub fn clean_text(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .filter(|value| !source_text_missing(Some(value)))
        .map(ToOwned::to_owned)
}

pub fn first_person_by_role(exts: &ExtensionMap, roles: &[&str]) -> Option<String> {
    let persons = exts.get("podcast")?.get("person")?;
    persons.iter().find_map(|person| {
        let role = person
            .attrs
            .get("role")
            .map(|role| role.to_ascii_lowercase())
            .unwrap_or_default();
        if roles
            .iter()
            .any(|candidate| role.contains(&candidate.to_ascii_lowercase()))
        {
            person
                .value
                .as_deref()
                .and_then(|value| clean_text(Some(value)))
        } else {
            None
        }
    })
}

// podcast:person -> JSON array [{ name, attrs }, ...]
pub fn collect_people_json(exts: &ExtensionMap) -> Option<String> {
    let persons = exts.get("podcast")?.get("person")?;
    let arr: Vec<JsonValue> = persons
        .iter()
        .map(|p| {
            json!({
                "name": p.value,
                "attrs": p.attrs,
            })
        })
        .collect();
    serde_json::to_string(&arr).ok()
}

pub fn ext_to_json(ext: &Extension) -> JsonValue {
    let children = ext
        .children
        .iter()
        .map(|(k, vec)| {
            let arr: Vec<JsonValue> = vec.iter().map(ext_to_json).collect();
            (k.clone(), JsonValue::Array(arr))
        })
        .collect::<serde_json::Map<String, JsonValue>>();

    json!({
        "value": ext.value,
        "attrs": ext.attrs,
        "children": children,
    })
}

/// The JSON of the first Lightning `podcast:value` block of one owner
/// (ADR 0099 Decision 1). A block of a different type is not read.
pub fn value_block_json(
    exts: &rss::extension::ExtensionMap,
    ns: &str,
    name: &str,
) -> Option<String> {
    let ext = exts.get(ns)?.get(name)?.iter().find(|block| {
        crate::rss::value_routes::is_lightning_block_type(
            block.attrs.get("type").map(String::as_str),
        )
    })?;
    serde_json::to_string(&ext_to_json(ext)).ok()
}

// "123", "03:45", "1:02:03" -> seconds
pub fn parse_itunes_duration(raw: &str) -> Option<i64> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }

    let parts: Vec<&str> = raw.split(':').collect();
    let nums: Vec<i64> = parts
        .iter()
        .map(|p| p.parse::<i64>().ok())
        .collect::<Option<_>>()?;

    if nums.len() > 3 {
        return None;
    }
    nums.into_iter().try_fold(0_i64, |total, part| {
        total.checked_mul(60)?.checked_add(part)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A feed is untrusted input. A duration that is too long for the type
    /// gives no value and does not stop the app.
    #[test]
    fn a_duration_that_is_too_long_gives_no_value() {
        assert_eq!(parse_itunes_duration("9223372036854775807:00"), None);
        assert_eq!(parse_itunes_duration("9223372036854775807:00:00"), None);
        assert_eq!(parse_itunes_duration("0:9223372036854775807:00"), None);
        assert_eq!(parse_itunes_duration("1:02:03"), Some(3723));
    }
}
