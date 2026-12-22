//! The art of a collection in the logo frame (ADR 0084 Decision 12).
//!
//! A collection is a singles group, an artist page or a playlist. This
//! module gives each art choice. It is pure, and it carries no renderer
//! type. The renderer maps [`CollectionKind`] to its entity color, and the
//! image cache composes the mosaic off the UI thread.

#![warn(clippy::pedantic)]

use musicindex_api::{entity_artwork, EntityArtwork};

/// The kind of a collection. It selects the entity color of the frame when
/// the collection has no cover.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) enum CollectionKind {
    /// A singles group. It uses the release color.
    SinglesGroup,
    /// An artist feed page or an Artists row. It uses the artist color.
    Artist,
    /// A playlist. It uses the playlist color.
    Playlist,
    /// A release that has no cover of its own, such as a live item's feed
    /// (ADR 0089 packet 011). It uses the release color.
    Release,
}

/// The art choice of one collection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum CollectionArtVm {
    /// The image that the collection gives, as a square cover.
    /// `fallback` is the choice for an image that does not load.
    ProvidedImage {
        url: String,
        fallback: Box<CollectionArtVm>,
    },
    /// One cover, as a square cover.
    SingleCover(String),
    /// The cells of the logo mosaic, after the repeat rule.
    Mosaic([String; 4]),
    /// No cover: the logo in the entity color of the kind.
    EntityColor(CollectionKind),
}

impl CollectionArtVm {
    /// Gives the art choice of one collection.
    ///
    /// `covers` comes newest first, or in collection order. The shared
    /// function `entity_artwork` makes the choice (musicindex ADR 0021
    /// R-ART-3 item 2, ADR 0040 R-ART-7 item 2). A URL that is not a good
    /// image URL is dropped. A provided image keeps the choice of the covers
    /// as its fallback.
    #[must_use]
    pub(crate) fn resolve<I, S>(provided: Option<&str>, covers: I, kind: CollectionKind) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let covers: Vec<Option<String>> = covers
            .into_iter()
            .map(|cover| Some(cover.as_ref().to_owned()))
            .collect();
        let art = match entity_artwork(None, &covers) {
            EntityArtwork::Image { url } => Self::SingleCover(url),
            EntityArtwork::Mosaic { cells } => Self::Mosaic(cells),
            EntityArtwork::Placeholder => Self::EntityColor(kind),
        };
        // With no cover, an image can only be the provided image.
        match provided.map(|url| entity_artwork(Some(url), &[])) {
            Some(EntityArtwork::Image { url }) => Self::ProvidedImage {
                url,
                fallback: Box::new(art),
            },
            _ => art,
        }
    }

    /// The choice for a provided image that does not load. Each other
    /// choice gives itself.
    #[must_use]
    pub(crate) fn without_provided(&self) -> Self {
        match self {
            Self::ProvidedImage { fallback, .. } => fallback.as_ref().clone(),
            other => other.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(name: &str) -> String {
        format!("https://example.test/{name}.jpg")
    }

    fn mosaic(names: [&str; 4]) -> CollectionArtVm {
        CollectionArtVm::Mosaic(names.map(url))
    }

    /// The shared choice drops an empty URL, a repeated URL and a URL that is
    /// not a web URL, and the repeat rule fills the four cells.
    #[test]
    fn adr_0084_logo_frame_r11_01_covers_give_the_mosaic() {
        let covers = [
            url("a"),
            " ".to_owned(),
            format!(" {} ", url("a")),
            "file:///x.jpg".to_owned(),
            url("b"),
        ];
        assert_eq!(
            CollectionArtVm::resolve(None, &covers, CollectionKind::Playlist),
            mosaic(["a", "b", "b", "a"])
        );
        assert_eq!(
            CollectionArtVm::resolve(None, &covers[..4], CollectionKind::Playlist),
            CollectionArtVm::SingleCover(url("a"))
        );
    }

    /// R11-03: a provided image wins over four covers, and
    /// `without_provided` gives the mosaic. A provided text that is not a web
    /// URL gives the covers.
    #[test]
    fn adr_0084_logo_frame_r11_03_provided_image_wins() {
        let covers = ["a", "b", "c", "d"].map(url);
        let art = CollectionArtVm::resolve(
            Some(&format!(" {} ", url("feed"))),
            &covers,
            CollectionKind::Artist,
        );
        let mosaic = mosaic(["a", "b", "c", "d"]);
        assert_eq!(
            art,
            CollectionArtVm::ProvidedImage {
                url: url("feed"),
                fallback: Box::new(mosaic.clone()),
            }
        );
        assert_eq!(art.without_provided(), mosaic);
        assert_eq!(mosaic.without_provided(), mosaic);
        for provided in ["  ", "feed.jpg"] {
            assert_eq!(
                CollectionArtVm::resolve(Some(provided), &covers, CollectionKind::Artist),
                mosaic
            );
        }
    }

    /// R11-04: no cover gives the entity color of the collection kind.
    #[test]
    fn adr_0084_logo_frame_r11_04_entity_color() {
        for kind in [
            CollectionKind::SinglesGroup,
            CollectionKind::Artist,
            CollectionKind::Playlist,
            CollectionKind::Release,
        ] {
            assert_eq!(
                CollectionArtVm::resolve(None, Vec::<String>::new(), kind),
                CollectionArtVm::EntityColor(kind)
            );
        }
    }
}
