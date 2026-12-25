//! The audio sources of a track, in the order of the shared crate.
//!
//! `musicindex-feed` owns the order and the failure rule (musicindex ADR 0150
//! R-SOURCEORDER-1 to R-SOURCEORDER-3, ADR 0075 Decision E). This module gives
//! the crate the media elements of an item and the media types that `HitIt`
//! can read. It has no choice rule of its own.
#![warn(clippy::pedantic)]

pub use musicindex_feed::MediaCandidate;
use musicindex_feed::{
    alternate_sources, media_candidates, AlternateInput, EnclosureInput, ItemMedia, PlayableTypes,
    SourceAction, SourceInput, SourceTrial,
};

use crate::api::Track;

/// The media types that a download can read. Each app owns its list
/// (musicindex ADR 0150 R-SOURCEORDER-3 item 5).
///
/// The list includes the spellings that feeds give for these formats, and the
/// two types for unknown bytes. The first bytes of the file give the format.
const PLAYABLE_TYPES: &[&str] = &[
    "audio/mpeg",
    "audio/mp3",
    "audio/mpg",
    "audio/x-mp3",
    "audio/x-mpeg",
    "audio/mpeg3",
    "audio/x-mpeg-3",
    "audio/flac",
    "audio/x-flac",
    "audio/mp4",
    "audio/m4a",
    "audio/x-m4a",
    "audio/aac",
    "audio/ogg",
    "application/ogg",
    "audio/vorbis",
    "audio/opus",
    "audio/wav",
    "audio/x-wav",
    "audio/wave",
    "audio/vnd.wave",
    "application/octet-stream",
    "binary/octet-stream",
];

fn playable() -> PlayableTypes {
    PlayableTypes::Only(PLAYABLE_TYPES.iter().map(ToString::to_string).collect())
}

/// Gives the bitrate as a whole number, by the rule of `stophammer-parser`.
fn whole_bitrate(text: &str) -> Option<i64> {
    let value = text.parse::<f64>().ok()?.round();
    // The exclusive limit is 2^63, because `f64` cannot hold `i64::MAX`.
    if !(0.0..9_223_372_036_854_775_808.0).contains(&value) {
        return None;
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the value is rounded and in the range"
    )]
    Some(value as i64)
}

/// Gives the candidates of an RSS item.
pub(crate) fn item_candidates(item: &rss::Item) -> Vec<MediaCandidate> {
    let attribute = |element: &rss::extension::Extension, name: &str| {
        element
            .attrs
            .get(name)
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
    };
    let alternates = item
        .extensions()
        .get("podcast")
        .and_then(|podcast| podcast.get("alternateEnclosure"))
        .into_iter()
        .flatten()
        .map(|alternate| AlternateInput {
            mime_type: attribute(alternate, "type"),
            sources: alternate
                .children
                .get("source")
                .into_iter()
                .flatten()
                .filter_map(|source| attribute(source, "uri"))
                .collect(),
            title: attribute(alternate, "title"),
            bitrate: attribute(alternate, "bitrate").and_then(|value| whole_bitrate(&value)),
            height: attribute(alternate, "height")
                .and_then(|value| value.parse().ok())
                .filter(|height: &i64| *height >= 0),
            lang: attribute(alternate, "lang"),
            codecs: attribute(alternate, "codecs"),
            rel: attribute(alternate, "rel"),
            default: attribute(alternate, "default")
                .is_some_and(|value| value.eq_ignore_ascii_case("true")),
        })
        .collect();
    let media = ItemMedia {
        enclosure: item.enclosure().map(|enclosure| EnclosureInput {
            url: enclosure.url().to_owned(),
            mime_type: Some(enclosure.mime_type().to_owned()),
        }),
        alternates,
    };
    media_candidates(&media, &playable())
}

/// Gives the candidates of a track.
///
/// The stored RSS candidates come first. A track with none uses the fields of
/// the `MusicIndex` answer. `is_default` gives the default alternate
/// (R-SOURCEORDER-1 item 1). An answer with no such field gives none
/// (R-SOURCEORDER-3 item 3).
fn track_candidates(track: &Track) -> Vec<MediaCandidate> {
    if !track.media_candidates.is_empty() {
        return track.media_candidates.clone();
    }
    let (primary, mut alternates): (Vec<_>, Vec<_>) = track
        .source_enclosures
        .iter()
        .flatten()
        .partition(|enclosure| enclosure.is_primary == Some(true));
    alternates.sort_by_key(|alternate| alternate.position);
    let enclosure = primary
        .iter()
        .find(|enclosure| enclosure.url.is_some())
        .map(|enclosure| (&enclosure.url, &enclosure.mime_type))
        .or(Some((&track.enclosure_url, &track.enclosure_type)))
        .and_then(|(url, mime_type)| {
            Some(EnclosureInput {
                url: url.clone()?,
                mime_type: mime_type.clone(),
            })
        });
    let media = ItemMedia {
        enclosure,
        alternates: alternates
            .into_iter()
            .map(|alternate| AlternateInput {
                mime_type: alternate.mime_type.clone(),
                sources: alternate_sources(
                    alternate.url.as_deref(),
                    alternate.sources.iter().map(|source| source.uri.as_str()),
                ),
                title: alternate.title.clone(),
                // The decode of `SourceEnclosure` does not read these fields.
                bitrate: None,
                height: None,
                lang: None,
                codecs: None,
                rel: alternate.rel.clone(),
                default: alternate.is_default == Some(true),
            })
            .collect(),
    };
    media_candidates(&media, &playable())
}

/// Starts the trial of the sources of a track. The action is the first source.
pub(crate) fn start_trial(track: &Track) -> (SourceTrial, SourceAction) {
    let mut trial = SourceTrial::new(track_candidates(track));
    let first = trial.step(SourceInput::Start);
    (trial, first)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::SourceEnclosure;
    use crate::audio_format::AudioFormat;

    fn item(elements: &str) -> rss::Item {
        let text = format!(
            r#"<rss version="2.0" xmlns:podcast="https://podcastindex.org/namespace/1.0"><channel><title>T</title><link>https://a.test</link><description>D</description><item><guid>1</guid>{elements}</item></channel></rss>"#
        );
        rss::Channel::read_from(text.as_bytes())
            .unwrap()
            .into_items()
            .remove(0)
    }

    fn urls(candidates: &[MediaCandidate]) -> Vec<&str> {
        candidates
            .iter()
            .flat_map(|candidate| candidate.sources.iter().map(String::as_str))
            .collect()
    }

    /// R-SOURCEORDER-1: the default alternate comes before the enclosure, each
    /// source stays, and a different version of the song is not a candidate.
    #[test]
    fn musicindex_adr_0150_rss_item_gives_each_source_in_the_shared_order() {
        let item = item(
            r#"<enclosure url="https://a.test/main.mp3" type="audio/mpeg" length="1"/>
            <podcast:alternateEnclosure type="audio/ogg"><podcast:source uri="ipfs://x"/><podcast:source uri="https://a.test/1.ogg"/><podcast:source uri="https://b.test/1.ogg"/></podcast:alternateEnclosure>
            <podcast:alternateEnclosure type="audio/mpeg" rel="instrumental"><podcast:source uri="https://a.test/inst.mp3"/></podcast:alternateEnclosure>
            <podcast:alternateEnclosure type="video/mp4"><podcast:source uri="https://a.test/v.mp4"/></podcast:alternateEnclosure>
            <podcast:alternateEnclosure type="audio/flac" default="true"><podcast:source uri="https://a.test/d.flac"/></podcast:alternateEnclosure>"#,
        );
        assert_eq!(
            urls(&item_candidates(&item)),
            [
                "https://a.test/d.flac",
                "https://a.test/main.mp3",
                "https://a.test/1.ogg",
                "https://b.test/1.ogg",
            ]
        );
    }

    /// R-SOURCEORDER-1 item 3: an enclosure with no media type stays.
    #[test]
    fn musicindex_adr_0150_enclosure_with_an_empty_type_stays() {
        let item = item(r#"<enclosure url="https://a.test/play?id=1" type="" length="1"/>"#);
        assert_eq!(urls(&item_candidates(&item)), ["https://a.test/play?id=1"]);
    }

    /// An alternate keeps the facts of its version. A number that is not
    /// valid gives no value.
    #[test]
    fn musicindex_adr_0150_rss_alternate_keeps_its_version_facts() {
        let facts = |attributes: &str| {
            let item = item(&format!(
                r#"<podcast:alternateEnclosure type="audio/ogg" {attributes}><podcast:source uri="https://a.test/1.ogg"/></podcast:alternateEnclosure>"#
            ));
            item_candidates(&item).remove(0)
        };
        let full = facts(r#"title="High" bitrate="128000.6" height="720" lang="en" codecs="opus""#);
        assert_eq!(full.title.as_deref(), Some("High"));
        assert_eq!((full.bitrate, full.height), (Some(128_001), Some(720)));
        assert_eq!(full.lang.as_deref(), Some("en"));
        assert_eq!(full.codecs.as_deref(), Some("opus"));

        let invalid = facts(r#"bitrate="-1" height="tall""#);
        assert_eq!((invalid.bitrate, invalid.height), (None, None));
        for bitrate in ["NaN", "inf", "1e30", "fast"] {
            assert_eq!(whole_bitrate(bitrate), None, "{bitrate}");
        }
    }

    #[test]
    fn musicindex_adr_0150_index_track_puts_the_enclosure_before_the_alternates() {
        let source = |url: &str, mime: &str, primary, position| SourceEnclosure {
            url: Some(url.into()),
            mime_type: Some(mime.into()),
            is_primary: Some(primary),
            position: Some(position),
            ..SourceEnclosure::default()
        };
        let track = Track {
            source_enclosures: Some(vec![
                source("https://a.test/2.ogg", "audio/ogg", false, 2),
                source("https://a.test/1.flac", "audio/flac", false, 1),
                source("https://a.test/main.mp3", "audio/mpeg", true, 0),
            ]),
            ..Track::default()
        };
        assert_eq!(
            urls(&track_candidates(&track)),
            [
                "https://a.test/main.mp3",
                "https://a.test/1.flac",
                "https://a.test/2.ogg"
            ]
        );
    }

    /// R-SOURCEORDER-1 item 1: the default flag of the index puts its
    /// alternate before the enclosure and before an earlier alternate.
    #[test]
    fn musicindex_adr_0150_index_track_puts_the_default_alternate_first() {
        let track: Track = serde_json::from_str(
            r#"{"source_enclosures": [
                {"url": "https://a.test/main.mp3", "mime_type": "audio/mpeg", "is_primary": true, "is_default": false, "position": 0},
                {"url": "https://a.test/1.ogg", "mime_type": "audio/ogg", "is_primary": false, "is_default": false, "position": 1},
                {"url": "https://a.test/2.flac", "mime_type": "audio/flac", "is_primary": false, "is_default": true, "position": 2}
            ]}"#,
        )
        .unwrap();
        assert_eq!(
            urls(&track_candidates(&track)),
            [
                "https://a.test/2.flac",
                "https://a.test/main.mp3",
                "https://a.test/1.ogg"
            ]
        );
    }

    /// R-SOURCEORDER-1 item 4: an index alternate keeps each of its sources in
    /// feed order. The `url` field can be null while the list has sources.
    #[test]
    fn musicindex_adr_0150_index_alternate_keeps_each_source_in_feed_order() {
        for url in [r#""https://a.test/one.flac""#, "null"] {
            let track: Track = serde_json::from_str(&format!(
                r#"{{"source_enclosures": [
                    {{"url": "https://a.test/main.mp3", "mime_type": "audio/mpeg", "is_primary": true, "is_default": false, "position": 0, "sources": []}},
                    {{"url": {url}, "mime_type": "audio/flac", "is_primary": false, "is_default": true, "position": 1, "sources": [
                        {{"uri": "https://a.test/one.flac", "content_type": null}},
                        {{"uri": "https://b.test/two.flac", "content_type": "audio/flac"}}
                    ]}}
                ]}}"#
            ))
            .unwrap();
            let candidates = track_candidates(&track);
            assert_eq!(candidates.len(), 2, "{url}");
            assert_eq!(
                candidates[0].sources,
                ["https://a.test/one.flac", "https://b.test/two.flac"],
                "{url}"
            );
        }
    }

    /// A type that the tag crate starts to read must not disappear here.
    #[test]
    fn playable_types_have_each_known_format() {
        let formats: Vec<_> = PLAYABLE_TYPES
            .iter()
            .filter_map(|mime| AudioFormat::from_declared_mime(mime))
            .collect();
        for format in [
            AudioFormat::Mp3,
            AudioFormat::Flac,
            AudioFormat::Mp4,
            AudioFormat::OggVorbis,
            AudioFormat::OggOpus,
            AudioFormat::Wav,
        ] {
            assert!(formats.contains(&format), "no media type for {format:?}");
        }
    }
}
