//! WCAG 2.1 contrast-ratio math + a static matrix of acceptable
//! foreground/background pairs.
//!
//! Used by unit tests to guarantee every text-on-surface combination we ship
//! meets the WCAG AA threshold (4.5:1 for normal text, 3:1 for large text /
//! UI components). The matrix is the source of truth: every legitimate pair
//! is enumerated, and any token combination *not* listed is implicitly
//! "do not use".
//!
//! Why not enforce at compile time? WCAG luminance requires `f32::powf`,
//! which is not `const fn` in stable Rust. A proc-macro / build-script
//! enforcement would add complexity without changing the failure mode —
//! `cargo test` already gates every PR.

#![warn(clippy::pedantic)]

use gpui::Rgba;

use super::tokens::SemanticColor;

/// Required contrast ratio per WCAG 2.1 success criterion 1.4.3 / 1.4.11.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContrastLevel {
    /// 4.5 : 1 — normal body text (AA).
    NormalText,
    /// 3.0 : 1 — large text (≥18 pt or ≥14 pt bold) and graphical UI
    /// components (icons, focus rings, separators on adjacent surface).
    LargeOrGraphic,
}

impl ContrastLevel {
    #[must_use]
    pub const fn min_ratio(self) -> f32 {
        match self {
            Self::NormalText => 4.5,
            Self::LargeOrGraphic => 3.0,
        }
    }
}

/// Compute the WCAG 2.1 contrast ratio between two colors.
///
/// Returns a value in `[1.0, 21.0]`. Order of arguments does not matter.
#[must_use]
pub fn ratio(a: Rgba, b: Rgba) -> f32 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (lighter, darker) = if la > lb { (la, lb) } else { (lb, la) };
    (lighter + 0.05) / (darker + 0.05)
}

/// Composite `fg` over an opaque `bg`.
#[must_use]
pub fn composite_over(fg: Rgba, bg: Rgba) -> Rgba {
    let alpha = fg.a.clamp(0.0, 1.0);
    let inverse_alpha = 1.0 - alpha;
    Rgba {
        r: fg.r.mul_add(alpha, bg.r * inverse_alpha),
        g: fg.g.mul_add(alpha, bg.g * inverse_alpha),
        b: fg.b.mul_add(alpha, bg.b * inverse_alpha),
        a: 1.0,
    }
}

/// WCAG relative luminance of an sRGB color (alpha is ignored).
#[must_use]
pub fn relative_luminance(c: Rgba) -> f32 {
    0.2126 * linearize(c.r) + 0.7152 * linearize(c.g) + 0.0722 * linearize(c.b)
}

pub(crate) fn linearize(channel: f32) -> f32 {
    if channel <= 0.039_28 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

/// The inverse of `linearize`: a linear channel back to sRGB.
pub(crate) fn delinearize(channel: f32) -> f32 {
    if channel <= 0.003_040_7 {
        channel * 12.92
    } else {
        1.055f32.mul_add(channel.powf(1.0 / 2.4), -0.055)
    }
}

// -----------------------------------------------------------------------------
// Pair matrix — the canonical list of legal foreground/background combos.
// -----------------------------------------------------------------------------

/// A required (foreground, background) token combination plus the WCAG level
/// it must meet. Tests iterate this matrix in both `Light` and `Dark`
/// appearances; if any pair drops below threshold the build fails.
#[derive(Debug, Clone, Copy)]
pub struct ContrastPair {
    pub fg: SemanticColor,
    pub bg: SemanticColor,
    pub level: ContrastLevel,
    pub note: &'static str,
}

/// Every text-on-surface or graphic-on-surface combination that the app uses.
/// Add a new entry whenever a primitive renders a new token pairing.
pub const REQUIRED_PAIRS: &[ContrastPair] = &[
    // HitIt ADR 0120 Decision 5: required-field asterisks use Danger.
    ContrastPair {
        fg: SemanticColor::Danger,
        bg: SemanticColor::SystemBackground,
        level: ContrastLevel::NormalText,
        note: "ADR 0120 required-field asterisk on canvas, Settings and dialog",
    },
    ContrastPair {
        fg: SemanticColor::Danger,
        bg: SemanticColor::GroupBackground,
        level: ContrastLevel::NormalText,
        note: "ADR 0120 required-field asterisk on group surface",
    },
    // musicindex ADR 0063 R-CHECK-1 item 3: the border of a clear check
    // box on each surface where a clear box can be. A row or a tile is on
    // the canvas, and its hover fill is the group level. A selected row
    // or tile has a checked box, which has the accent border.
    ContrastPair {
        fg: SemanticColor::CheckboxBorder,
        bg: SemanticColor::SystemBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "clear check box border on canvas",
    },
    ContrastPair {
        fg: SemanticColor::CheckboxBorder,
        bg: SemanticColor::GroupBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "clear check box border on a hovered row",
    },
    // ADR 0084 Decision 10: the keyboard focus of a list row (operator
    // check of 2026-10-19).
    ContrastPair {
        fg: SemanticColor::Focus,
        bg: SemanticColor::SystemBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "keyboard focus ring of a list row on canvas",
    },
    ContrastPair {
        fg: SemanticColor::Focus,
        bg: SemanticColor::SystemBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "focus ring on canvas",
    },
    ContrastPair {
        fg: SemanticColor::Focus,
        bg: SemanticColor::SelectedContent,
        level: ContrastLevel::LargeOrGraphic,
        note: "keyboard focus ring of a selected list row",
    },
    // Body text on the three background tiers.
    ContrastPair {
        fg: SemanticColor::Label,
        bg: SemanticColor::SystemBackground,
        level: ContrastLevel::NormalText,
        note: "primary body text on canvas",
    },
    ContrastPair {
        fg: SemanticColor::Label,
        bg: SemanticColor::GroupBackground,
        level: ContrastLevel::NormalText,
        note: "primary body text on group level",
    },
    ContrastPair {
        fg: SemanticColor::Label,
        bg: SemanticColor::HoverBackground,
        level: ContrastLevel::NormalText,
        note: "primary body text on hover fill",
    },
    // Secondary labels — still must hit 4.5:1 for body text.
    ContrastPair {
        fg: SemanticColor::SecondaryLabel,
        bg: SemanticColor::SystemBackground,
        level: ContrastLevel::NormalText,
        note: "secondary body text on canvas",
    },
    ContrastPair {
        fg: SemanticColor::SecondaryLabel,
        bg: SemanticColor::GroupBackground,
        level: ContrastLevel::NormalText,
        note: "secondary body text on group level",
    },
    // A list row uses the tertiary label for its text, so it needs 4.5:1. The
    // quaternary label is for a UI hint only.
    ContrastPair {
        fg: SemanticColor::TertiaryLabel,
        bg: SemanticColor::SystemBackground,
        level: ContrastLevel::NormalText,
        note: "tertiary text on canvas",
    },
    ContrastPair {
        fg: SemanticColor::TertiaryLabel,
        bg: SemanticColor::GroupBackground,
        level: ContrastLevel::NormalText,
        note: "tertiary text on group level",
    },
    // Accent text on canvas (links, active labels).
    ContrastPair {
        fg: SemanticColor::Accent,
        bg: SemanticColor::SystemBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "accent link / button text on canvas",
    },
    ContrastPair {
        fg: SemanticColor::Accent,
        bg: SemanticColor::GroupBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "accent link / button text on group level",
    },
    // Filled-button text on accent fill. Button labels per Apple HIG are
    // always at large-text scale (>=17pt regular or >=14pt bold), which
    // qualifies under WCAG 1.4.3 large-text rules at 3:1.
    ContrastPair {
        fg: SemanticColor::OnAccent,
        bg: SemanticColor::Accent,
        level: ContrastLevel::LargeOrGraphic,
        note: "filled-accent button label (large/bold per HIG)",
    },
    // Status text on its own colored fill (filled status pills / badges).
    // Same large-text justification.
    ContrastPair {
        fg: SemanticColor::OnSuccess,
        bg: SemanticColor::Success,
        level: ContrastLevel::LargeOrGraphic,
        note: "filled success badge",
    },
    ContrastPair {
        fg: SemanticColor::OnWarning,
        bg: SemanticColor::Warning,
        level: ContrastLevel::LargeOrGraphic,
        note: "filled warning badge",
    },
    ContrastPair {
        fg: SemanticColor::OnDanger,
        bg: SemanticColor::Danger,
        level: ContrastLevel::LargeOrGraphic,
        note: "filled danger badge",
    },
    ContrastPair {
        fg: SemanticColor::OnInfo,
        bg: SemanticColor::Info,
        level: ContrastLevel::LargeOrGraphic,
        note: "filled info badge",
    },
    // Inline status TEXT on canvas — uses the *Label tokens, must hit 4.5:1.
    ContrastPair {
        fg: SemanticColor::SuccessLabel,
        bg: SemanticColor::SystemBackground,
        level: ContrastLevel::NormalText,
        note: "inline success text on canvas",
    },
    ContrastPair {
        fg: SemanticColor::WarningLabel,
        bg: SemanticColor::SystemBackground,
        level: ContrastLevel::NormalText,
        note: "inline warning text on canvas",
    },
    ContrastPair {
        fg: SemanticColor::DangerLabel,
        bg: SemanticColor::SystemBackground,
        level: ContrastLevel::NormalText,
        note: "inline danger text on canvas",
    },
    ContrastPair {
        fg: SemanticColor::InfoLabel,
        bg: SemanticColor::SystemBackground,
        level: ContrastLevel::NormalText,
        note: "inline info text on canvas",
    },
    // Same on raised surface (popovers, sheets).
    ContrastPair {
        fg: SemanticColor::SuccessLabel,
        bg: SemanticColor::GroupBackground,
        level: ContrastLevel::NormalText,
        note: "inline success text on group level",
    },
    ContrastPair {
        fg: SemanticColor::WarningLabel,
        bg: SemanticColor::GroupBackground,
        level: ContrastLevel::NormalText,
        note: "inline warning text on group level",
    },
    ContrastPair {
        fg: SemanticColor::DangerLabel,
        bg: SemanticColor::GroupBackground,
        level: ContrastLevel::NormalText,
        note: "inline danger text on group level",
    },
    ContrastPair {
        fg: SemanticColor::InfoLabel,
        bg: SemanticColor::GroupBackground,
        level: ContrastLevel::NormalText,
        note: "inline info text on group level",
    },
    // Diff colors on canvas — used as glyphs & short tags, treat as graphic.
    ContrastPair {
        fg: SemanticColor::DiffMatch,
        bg: SemanticColor::SystemBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "diff = match glyph on canvas",
    },
    ContrastPair {
        fg: SemanticColor::DiffDifferent,
        bg: SemanticColor::SystemBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "diff ≠ glyph on canvas",
    },
    ContrastPair {
        fg: SemanticColor::DiffMissing,
        bg: SemanticColor::SystemBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "diff ∅ glyph on canvas",
    },
    // Borders & separators must hit 3:1 against their adjacent surface.
    ContrastPair {
        fg: SemanticColor::OpaqueSeparator,
        bg: SemanticColor::SystemBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "opaque separator hairline",
    },
    // ADR 0101 Decision 1: label text on the new sidebar surface.
    ContrastPair {
        fg: SemanticColor::Label,
        bg: SemanticColor::SidebarBackground,
        level: ContrastLevel::NormalText,
        note: "primary body text on sidebar surface",
    },
    ContrastPair {
        fg: SemanticColor::SecondaryLabel,
        bg: SemanticColor::SidebarBackground,
        level: ContrastLevel::NormalText,
        note: "secondary body text on sidebar surface",
    },
    ContrastPair {
        fg: SemanticColor::TertiaryLabel,
        bg: SemanticColor::SidebarBackground,
        level: ContrastLevel::NormalText,
        note: "tertiary text on sidebar surface",
    },
    // ADR 0101 Decision 2: each entity color as a small dot against every
    // background tier, including the sidebar surface.
    ContrastPair {
        fg: SemanticColor::EntityFeed,
        bg: SemanticColor::SystemBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "feed entity dot on canvas",
    },
    ContrastPair {
        fg: SemanticColor::EntityFeed,
        bg: SemanticColor::GroupBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "feed entity dot on group level",
    },
    ContrastPair {
        fg: SemanticColor::EntityFeed,
        bg: SemanticColor::HoverBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "feed entity dot on hover fill",
    },
    ContrastPair {
        fg: SemanticColor::EntityFeed,
        bg: SemanticColor::SidebarBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "feed entity dot on sidebar surface",
    },
    ContrastPair {
        fg: SemanticColor::EntityTrack,
        bg: SemanticColor::SystemBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "track entity dot on canvas",
    },
    ContrastPair {
        fg: SemanticColor::EntityTrack,
        bg: SemanticColor::GroupBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "track entity dot on group level",
    },
    ContrastPair {
        fg: SemanticColor::EntityTrack,
        bg: SemanticColor::HoverBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "track entity dot on hover fill",
    },
    ContrastPair {
        fg: SemanticColor::EntityTrack,
        bg: SemanticColor::SidebarBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "track entity dot on sidebar surface",
    },
    ContrastPair {
        fg: SemanticColor::EntityPlaylist,
        bg: SemanticColor::SystemBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "playlist entity dot on canvas",
    },
    ContrastPair {
        fg: SemanticColor::EntityPlaylist,
        bg: SemanticColor::GroupBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "playlist entity dot on group level",
    },
    ContrastPair {
        fg: SemanticColor::EntityPlaylist,
        bg: SemanticColor::HoverBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "playlist entity dot on hover fill",
    },
    ContrastPair {
        fg: SemanticColor::EntityPlaylist,
        bg: SemanticColor::SidebarBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "playlist entity dot on sidebar surface",
    },
    ContrastPair {
        fg: SemanticColor::EntityArtist,
        bg: SemanticColor::SystemBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "artist entity dot on canvas",
    },
    ContrastPair {
        fg: SemanticColor::EntityArtist,
        bg: SemanticColor::GroupBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "artist entity dot on group level",
    },
    ContrastPair {
        fg: SemanticColor::EntityArtist,
        bg: SemanticColor::HoverBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "artist entity dot on hover fill",
    },
    ContrastPair {
        fg: SemanticColor::EntityArtist,
        bg: SemanticColor::SidebarBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "artist entity dot on sidebar surface",
    },
    ContrastPair {
        fg: SemanticColor::EntityLive,
        bg: SemanticColor::SystemBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "live entity dot on canvas",
    },
    ContrastPair {
        fg: SemanticColor::EntityLive,
        bg: SemanticColor::GroupBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "live entity dot on group level",
    },
    ContrastPair {
        fg: SemanticColor::EntityLive,
        bg: SemanticColor::HoverBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "live entity dot on hover fill",
    },
    ContrastPair {
        fg: SemanticColor::EntityLive,
        bg: SemanticColor::SidebarBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "live entity dot on sidebar surface",
    },
    ContrastPair {
        fg: SemanticColor::EntityHost,
        bg: SemanticColor::SystemBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "host entity dot on canvas",
    },
    ContrastPair {
        fg: SemanticColor::EntityHost,
        bg: SemanticColor::GroupBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "host entity dot on group level",
    },
    ContrastPair {
        fg: SemanticColor::EntityHost,
        bg: SemanticColor::HoverBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "host entity dot on hover fill",
    },
    ContrastPair {
        fg: SemanticColor::EntityHost,
        bg: SemanticColor::SidebarBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "host entity dot on sidebar surface",
    },
    ContrastPair {
        fg: SemanticColor::EntityAuthor,
        bg: SemanticColor::SystemBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "author entity dot on canvas",
    },
    ContrastPair {
        fg: SemanticColor::EntityAuthor,
        bg: SemanticColor::GroupBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "author entity dot on group level",
    },
    ContrastPair {
        fg: SemanticColor::EntityAuthor,
        bg: SemanticColor::HoverBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "author entity dot on hover fill",
    },
    ContrastPair {
        fg: SemanticColor::EntityAuthor,
        bg: SemanticColor::SidebarBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "author entity dot on sidebar surface",
    },
    ContrastPair {
        fg: SemanticColor::EntityLabel,
        bg: SemanticColor::SystemBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "label entity dot on canvas",
    },
    ContrastPair {
        fg: SemanticColor::EntityLabel,
        bg: SemanticColor::GroupBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "label entity dot on group level",
    },
    ContrastPair {
        fg: SemanticColor::EntityLabel,
        bg: SemanticColor::HoverBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "label entity dot on hover fill",
    },
    ContrastPair {
        fg: SemanticColor::EntityLabel,
        bg: SemanticColor::SidebarBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "label entity dot on sidebar surface",
    },
    ContrastPair {
        fg: SemanticColor::EntityPublisher,
        bg: SemanticColor::SystemBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "publisher entity dot on canvas",
    },
    ContrastPair {
        fg: SemanticColor::EntityPublisher,
        bg: SemanticColor::GroupBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "publisher entity dot on group level",
    },
    ContrastPair {
        fg: SemanticColor::EntityPublisher,
        bg: SemanticColor::HoverBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "publisher entity dot on hover fill",
    },
    ContrastPair {
        fg: SemanticColor::EntityPublisher,
        bg: SemanticColor::SidebarBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "publisher entity dot on sidebar surface",
    },
    ContrastPair {
        fg: SemanticColor::EntityProducer,
        bg: SemanticColor::SystemBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "producer entity dot on canvas",
    },
    ContrastPair {
        fg: SemanticColor::EntityProducer,
        bg: SemanticColor::GroupBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "producer entity dot on group level",
    },
    ContrastPair {
        fg: SemanticColor::EntityProducer,
        bg: SemanticColor::HoverBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "producer entity dot on hover fill",
    },
    ContrastPair {
        fg: SemanticColor::EntityProducer,
        bg: SemanticColor::SidebarBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "producer entity dot on sidebar surface",
    },
    ContrastPair {
        fg: SemanticColor::EntityNetwork,
        bg: SemanticColor::SystemBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "network entity dot on canvas",
    },
    ContrastPair {
        fg: SemanticColor::EntityNetwork,
        bg: SemanticColor::GroupBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "network entity dot on group level",
    },
    ContrastPair {
        fg: SemanticColor::EntityNetwork,
        bg: SemanticColor::HoverBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "network entity dot on hover fill",
    },
    ContrastPair {
        fg: SemanticColor::EntityNetwork,
        bg: SemanticColor::SidebarBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "network entity dot on sidebar surface",
    },
    ContrastPair {
        fg: SemanticColor::EntityHosting,
        bg: SemanticColor::SystemBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "hosting entity dot on canvas",
    },
    ContrastPair {
        fg: SemanticColor::EntityHosting,
        bg: SemanticColor::GroupBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "hosting entity dot on group level",
    },
    ContrastPair {
        fg: SemanticColor::EntityHosting,
        bg: SemanticColor::HoverBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "hosting entity dot on hover fill",
    },
    ContrastPair {
        fg: SemanticColor::EntityHosting,
        bg: SemanticColor::SidebarBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "hosting entity dot on sidebar surface",
    },
    ContrastPair {
        fg: SemanticColor::EntitySponsor,
        bg: SemanticColor::SystemBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "sponsor entity dot on canvas",
    },
    ContrastPair {
        fg: SemanticColor::EntitySponsor,
        bg: SemanticColor::GroupBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "sponsor entity dot on group level",
    },
    ContrastPair {
        fg: SemanticColor::EntitySponsor,
        bg: SemanticColor::HoverBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "sponsor entity dot on hover fill",
    },
    ContrastPair {
        fg: SemanticColor::EntitySponsor,
        bg: SemanticColor::SidebarBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "sponsor entity dot on sidebar surface",
    },
    ContrastPair {
        fg: SemanticColor::EntityCurator,
        bg: SemanticColor::SystemBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "curator entity dot on canvas",
    },
    ContrastPair {
        fg: SemanticColor::EntityCurator,
        bg: SemanticColor::GroupBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "curator entity dot on group level",
    },
    ContrastPair {
        fg: SemanticColor::EntityCurator,
        bg: SemanticColor::HoverBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "curator entity dot on hover fill",
    },
    ContrastPair {
        fg: SemanticColor::EntityCurator,
        bg: SemanticColor::SidebarBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "curator entity dot on sidebar surface",
    },
    ContrastPair {
        fg: SemanticColor::EntityPerson,
        bg: SemanticColor::SystemBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "person entity dot on canvas",
    },
    ContrastPair {
        fg: SemanticColor::EntityPerson,
        bg: SemanticColor::GroupBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "person entity dot on group level",
    },
    ContrastPair {
        fg: SemanticColor::EntityPerson,
        bg: SemanticColor::HoverBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "person entity dot on hover fill",
    },
    ContrastPair {
        fg: SemanticColor::EntityPerson,
        bg: SemanticColor::SidebarBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "person entity dot on sidebar surface",
    },
    // musicindex ADR 0045 R-ELEVATION-2: text on the group and open entry levels.
    ContrastPair {
        fg: SemanticColor::Label,
        bg: SemanticColor::OpenEntryBackground,
        level: ContrastLevel::NormalText,
        note: "primary text on open entry level",
    },
    ContrastPair {
        fg: SemanticColor::SecondaryLabel,
        bg: SemanticColor::OpenEntryBackground,
        level: ContrastLevel::NormalText,
        note: "secondary text on open entry level",
    },
    ContrastPair {
        fg: SemanticColor::SuccessLabel,
        bg: SemanticColor::OpenEntryBackground,
        level: ContrastLevel::NormalText,
        note: "success text on open entry level",
    },
    ContrastPair {
        fg: SemanticColor::WarningLabel,
        bg: SemanticColor::OpenEntryBackground,
        level: ContrastLevel::NormalText,
        note: "warning text on open entry level",
    },
    ContrastPair {
        fg: SemanticColor::DangerLabel,
        bg: SemanticColor::OpenEntryBackground,
        level: ContrastLevel::NormalText,
        note: "danger text on open entry level",
    },
    ContrastPair {
        fg: SemanticColor::InfoLabel,
        bg: SemanticColor::OpenEntryBackground,
        level: ContrastLevel::NormalText,
        note: "info text on open entry level",
    },
    // ADR 0101 Decision 1 and task 012: text on the floating fill, the hover fill and
    // the open entry level.
    ContrastPair {
        fg: SemanticColor::Label,
        bg: SemanticColor::FloatingBackground,
        level: ContrastLevel::NormalText,
        note: "primary text on floating fill",
    },
    ContrastPair {
        fg: SemanticColor::SecondaryLabel,
        bg: SemanticColor::FloatingBackground,
        level: ContrastLevel::NormalText,
        note: "secondary text on floating fill",
    },
    ContrastPair {
        fg: SemanticColor::TertiaryLabel,
        bg: SemanticColor::FloatingBackground,
        level: ContrastLevel::NormalText,
        note: "tertiary text on floating fill",
    },
    ContrastPair {
        fg: SemanticColor::Accent,
        bg: SemanticColor::FloatingBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "accent text on floating fill",
    },
    ContrastPair {
        fg: SemanticColor::SecondaryLabel,
        bg: SemanticColor::HoverBackground,
        level: ContrastLevel::NormalText,
        note: "secondary text on hover fill",
    },
    ContrastPair {
        fg: SemanticColor::TertiaryLabel,
        bg: SemanticColor::HoverBackground,
        level: ContrastLevel::NormalText,
        note: "tertiary text on hover fill",
    },
    ContrastPair {
        fg: SemanticColor::Accent,
        bg: SemanticColor::HoverBackground,
        level: ContrastLevel::LargeOrGraphic,
        note: "accent text on hover fill",
    },
    ContrastPair {
        fg: SemanticColor::WarningLabel,
        bg: SemanticColor::FloatingBackground,
        level: ContrastLevel::NormalText,
        note: "warning text on floating fill",
    },
    ContrastPair {
        fg: SemanticColor::DangerLabel,
        bg: SemanticColor::FloatingBackground,
        level: ContrastLevel::NormalText,
        note: "danger text on floating fill",
    },
    ContrastPair {
        fg: SemanticColor::TertiaryLabel,
        bg: SemanticColor::OpenEntryBackground,
        level: ContrastLevel::NormalText,
        note: "tertiary text on open entry level",
    },
];

// -----------------------------------------------------------------------------
// Tests.
// -----------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme_profile::ThemeProfile;
    use crate::ui::icons::IconName;
    use crate::ui::primitives::button::TINT_HOVER_ALPHA_STEP;
    use crate::ui::theme_profiles::resolve_profile_color;
    use crate::ui::tokens::{Appearance, SemanticColor};

    /// Sanity: black-on-white is the WCAG reference at 21 : 1.
    #[test]
    fn black_on_white_is_max_contrast() {
        let black = Rgba {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        };
        let white = Rgba {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 1.0,
        };
        let r = ratio(black, white);
        assert!((r - 21.0).abs() < 0.01, "expected 21:1 got {r}");
    }

    /// Sanity: identical colors give 1 : 1.
    #[test]
    fn same_color_is_one_to_one() {
        let c = Rgba {
            r: 0.5,
            g: 0.5,
            b: 0.5,
            a: 1.0,
        };
        let r = ratio(c, c);
        assert!((r - 1.0).abs() < 0.001, "expected 1:1 got {r}");
    }

    fn check_matrix(appearance: Appearance) {
        let mut failures = Vec::new();
        for pair in REQUIRED_PAIRS {
            let fg = pair.fg.resolve(appearance);
            let bg = pair.bg.resolve(appearance);
            let actual = ratio(fg, bg);
            let required = pair.level.min_ratio();
            if actual + 0.005 < required {
                failures.push(format!(
                    "{appearance:?}: {fg:?} on {bg:?} = {actual:.2}:1 (need {required:.2}:1) — {note}",
                    fg = pair.fg,
                    bg = pair.bg,
                    note = pair.note,
                ));
            }
        }
        assert!(
            failures.is_empty(),
            "WCAG contrast failures in {appearance:?} mode:\n{}",
            failures.join("\n")
        );
    }

    fn check_profile_matrix(profile: ThemeProfile) {
        let mut failures = Vec::new();
        for pair in REQUIRED_PAIRS {
            let fg = resolve_profile_color(profile, pair.fg);
            let bg = resolve_profile_color(profile, pair.bg);
            let actual = ratio(fg, bg);
            let required = pair.level.min_ratio();
            if actual + 0.005 < required {
                failures.push(format!(
                    "{profile:?}: {fg:?} on {bg:?} = {actual:.2}:1 (need {required:.2}:1) — {note}",
                    fg = pair.fg,
                    bg = pair.bg,
                    note = pair.note,
                ));
            }
        }
        assert!(
            failures.is_empty(),
            "WCAG contrast failures in {profile:?} profile:\n{}",
            failures.join("\n")
        );
    }

    fn tinted_button_background(
        profile: ThemeProfile,
        surface: SemanticColor,
        tint: SemanticColor,
        hover_step: f32,
    ) -> Rgba {
        let mut tint = resolve_profile_color(profile, tint);
        tint.a += hover_step;
        composite_over(tint, resolve_profile_color(profile, surface))
    }

    #[test]
    fn pressable_button_token_pairs_meet_wcag() {
        let profiles = [
            ThemeProfile::Dark,
            ThemeProfile::Light,
            ThemeProfile::HighContrastDark,
            ThemeProfile::HighContrastLight,
        ];
        let surfaces = [
            SemanticColor::SystemBackground,
            SemanticColor::GroupBackground,
            SemanticColor::OpenEntryBackground,
            SemanticColor::FloatingBackground,
            SemanticColor::HoverBackground,
        ];
        let mut failures = Vec::new();
        let required = ContrastLevel::LargeOrGraphic.min_ratio();

        for profile in profiles {
            let accent = resolve_profile_color(profile, SemanticColor::Accent);
            let label = resolve_profile_color(profile, SemanticColor::Label);
            let on_accent = resolve_profile_color(profile, SemanticColor::OnAccent);
            let danger_label = resolve_profile_color(profile, SemanticColor::DangerLabel);
            let accent_on_tint = resolve_profile_color(profile, SemanticColor::AccentOnTint);
            let actual = ratio(on_accent, accent);
            if actual + 0.005 < required {
                failures.push(format!(
                    "{profile:?}: filled button OnAccent on Accent = {actual:.2}:1; need {required:.2}:1"
                ));
            }

            for surface in surfaces {
                let surface_color = resolve_profile_color(profile, surface);
                let actual = ratio(accent, surface_color);
                if actual + 0.005 < required {
                    failures.push(format!(
                        "{profile:?}: plain button Accent on {surface:?} = {actual:.2}:1; need {required:.2}:1"
                    ));
                }

                // musicindex ADR 0042 R-ACT-5 item 4: the Neutral label has 4.5:1.
                for fill in [SemanticColor::ButtonFill, SemanticColor::ButtonFillHover] {
                    let background =
                        composite_over(resolve_profile_color(profile, fill), surface_color);
                    let actual = ratio(label, background);
                    if actual + 0.005 < ContrastLevel::NormalText.min_ratio() {
                        failures.push(format!(
                            "{profile:?}: Neutral button Label on {fill:?} over {surface:?} = {actual:.2}:1; need 4.5:1"
                        ));
                    }
                }

                // musicindex ADR 0131 R-ACT-14 item 2: the label of a tinted
                // button has 4.5:1 on each tint background at rest, at hover
                // and when pressed. A press shows the hover fill. The tint
                // plate of a glow header is the surface `SystemBackground`.
                // Fix: change the value of `AccentOnTint` in this profile.
                for (name, foreground, tint, need) in [
                    (
                        "tinted",
                        accent_on_tint,
                        SemanticColor::AccentTint,
                        ContrastLevel::NormalText.min_ratio(),
                    ),
                    (
                        "destructive",
                        danger_label,
                        SemanticColor::DangerTint,
                        required,
                    ),
                ] {
                    for (state, step) in [
                        ("rest", 0.0),
                        ("hover", TINT_HOVER_ALPHA_STEP),
                        ("pressed", TINT_HOVER_ALPHA_STEP),
                    ] {
                        let background = tinted_button_background(profile, surface, tint, step);
                        let actual = ratio(foreground, background);
                        if actual + 0.005 < need {
                            failures.push(format!(
                                "{profile:?}: {name} button at {state} on {surface:?} = {actual:.2}:1; need {need:.2}:1"
                            ));
                        }
                    }
                }
            }
        }

        assert!(
            failures.is_empty(),
            "pressable button contrast failures:\n{}",
            failures.join("\n")
        );
    }

    #[test]
    fn dark_palette_meets_wcag() {
        check_matrix(Appearance::Dark);
    }

    #[test]
    fn light_palette_meets_wcag() {
        check_matrix(Appearance::Light);
    }

    #[test]
    fn high_contrast_dark_profile_meets_wcag() {
        check_profile_matrix(ThemeProfile::HighContrastDark);
    }

    #[test]
    fn high_contrast_light_profile_meets_wcag() {
        check_profile_matrix(ThemeProfile::HighContrastLight);
    }

    #[test]
    fn high_contrast_profiles_are_distinct_from_base_profiles() {
        for token in [
            SemanticColor::SecondaryLabel,
            SemanticColor::Separator,
            SemanticColor::Accent,
            SemanticColor::Focus,
            SemanticColor::SelectedContent,
        ] {
            assert_ne!(
                resolve_profile_color(ThemeProfile::HighContrastDark, token),
                resolve_profile_color(ThemeProfile::Dark, token),
                "{token:?} should differ in high-contrast dark"
            );
            assert_ne!(
                resolve_profile_color(ThemeProfile::HighContrastLight, token),
                resolve_profile_color(ThemeProfile::Light, token),
                "{token:?} should differ in high-contrast light"
            );
        }
    }

    #[test]
    fn brand_protocol_icon_fills_contrast_on_current_dark_canvas() {
        let bg = SemanticColor::SystemBackground.resolve(Appearance::Dark);
        let required = ContrastLevel::LargeOrGraphic.min_ratio();
        for icon in [IconName::Rss, IconName::Nostr] {
            let fill = icon
                .brand_fill()
                .expect("brand/protocol icon exposes fill color");
            let actual = ratio(fill, bg);
            assert!(
                actual + 0.005 >= required,
                "{icon:?} brand fill = {actual:.2}:1 on dark canvas; need {required:.2}:1"
            );
        }
    }
}
