//! The PSG design system: what Panopage (全景頁, formerly PSG PDF and Pagewise) and the retired PSG Academic PDF
//! share, and what tells them apart.
//!
//! Both products take their names, brand colours, shape and spacing tokens and the release label
//! ("Beta") from here, so the two apps, their About windows and their window titles agree. The
//! written guide, with the logo rules, is `docs/brand.md`. Product identity used by installers
//! (app ids, upgrade codes, package names) lives in `packaging/products.toml`; the colours below
//! are checked against that file by this crate's tests.
//!
//! Colours are plain sRGB triples so every crate can use them without a UI dependency.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

/// An sRGB colour, `[r, g, b]`.
pub type Rgb = [u8; 3];

/// The organisation that publishes both products.
pub const PUBLISHER: &str = "Panorama Scholarly Group";
/// The short form of [`PUBLISHER`], as in the product names.
pub const PUBLISHER_SHORT: &str = "PSG";
/// The publisher line under a product name, in English: "A Panorama Scholarly Group product".
/// Interfaces translate it (Traditional Chinese "Panorama Scholarly Group 出品").
pub const BYLINE: &str = "A Panorama Scholarly Group product";
/// Panorama Scholarly Group's website.
pub const WEBSITE: &str = "https://panorama-sg.com/";
/// Panopage's own website (it kept the address it had as PSG PDF).
pub const PDF_WEBSITE: &str = "https://pdf.panorama-sg.com/";
/// The repository both products are developed and released from.
pub const REPOSITORY: &str = "https://github.com/WENSHAO521/psg-pdf";
/// Where both products' installers are published.
pub const RELEASES: &str = "https://github.com/WENSHAO521/psg-pdf/releases";
/// Where problems are reported.
pub const ISSUES: &str = "https://github.com/WENSHAO521/psg-pdf/issues";

/// Panopage's ink: the logo tile, text, and the filled marker of a selected mode (light theme).
pub const INK: Rgb = [0x1b, 0x1f, 0x27];
/// Panopage's paper: the logo's middle panel, and the warm ground of the light theme's chrome.
pub const PAPER: Rgb = [0xf2, 0xee, 0xe5];
/// Panopage's vermilion as an interface colour: the logo's horizon and sun (#D9432B) deepened so white
/// text on it keeps 4.5:1. Primary buttons, the active tool, focus, progress.
pub const VERMILION: Rgb = [0xc8, 0x38, 0x1f];

/// The logo's shared gold line work (both products).
pub const GOLD: Rgb = [0xd8, 0xae, 0x5c];
/// The logo's shared cream (paper) colour (both products).
pub const CREAM: Rgb = [0xf5, 0xef, 0xe1];

/// One of the two PSG products.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Product {
    /// Panopage (全景頁), formerly PSG PDF and Pagewise: professional PDF reading, editing and management.
    Pdf,
    /// PSG Academic PDF: scholarly typesetting and publication-grade PDF production.
    Academic,
}

impl Product {
    /// Both products, in the order they are presented.
    pub const ALL: [Product; 2] = [Product::Pdf, Product::Academic];

    /// The product id in `packaging/products.toml` (also the Cargo package and release file stem).
    pub const fn id(self) -> &'static str {
        match self {
            Product::Pdf => "psg-pdf",
            Product::Academic => "psg-academic-pdf",
        }
    }

    /// The product name, in window titles, menus, installers and the About window. Panopage was
    /// called PSG PDF until 0.20.3 and Pagewise from 0.21.0; see
    /// [`Product::former_name`] and [`Product::earlier_names`].
    pub const fn name(self) -> &'static str {
        match self {
            Product::Pdf => "Panopage",
            Product::Academic => "PSG Academic PDF",
        }
    }

    /// The product's Chinese name, written beside the Latin one ("Panopage 全景頁") and used for it in
    /// Traditional Chinese text; `None` for a product without one.
    pub const fn name_hant(self) -> Option<&'static str> {
        match self {
            Product::Pdf => Some("全景頁"),
            Product::Academic => None,
        }
    }

    /// The product's name in Simplified Chinese text; `None` for a product without one.
    pub const fn name_hans(self) -> Option<&'static str> {
        match self {
            Product::Pdf => Some("全景页"),
            Product::Academic => None,
        }
    }

    /// The name the product's installs were registered under before it was renamed, which they
    /// still use for their install footprint: the Windows install folder and registry key, the
    /// macOS bundle's file name, the settings folder. Those never change, so installed copies
    /// keep updating (`docs/products.md`, "Renamed products").
    pub const fn former_name(self) -> Option<&'static str> {
        match self {
            Product::Pdf => Some("PSG PDF"),
            Product::Academic => None,
        }
    }

    /// Every name the product was shown under before [`Product::name`], newest first: the names
    /// installed copies may have registered in Programs and Features and with the updater, so an
    /// update still recognises them. Empty for a product never renamed.
    pub const fn earlier_names(self) -> &'static [&'static str] {
        match self {
            Product::Pdf => &["Pagewise", "PSG PDF"],
            Product::Academic => &[],
        }
    }

    /// The one-line description used by installers, shortcuts and the update dialog
    /// (`tagline` in `packaging/products.toml`).
    pub const fn tagline(self) -> &'static str {
        match self {
            Product::Pdf => "Reading, organizing and protecting PDFs",
            Product::Academic => "Typesetting accepted articles with pdfLaTeX",
        }
    }

    /// The brand colour (`accent` in `packaging/products.toml`): Panopage's vermilion (the logo's
    /// seal red #D9432B, deepened so white text on it keeps 4.5:1), academic purple for PSG
    /// Academic PDF. It marks the product in the interface and in documents.
    pub const fn brand(self) -> Rgb {
        match self {
            Product::Pdf => VERMILION,
            Product::Academic => [0x5b, 0x2a, 0x78],
        }
    }

    /// The deep end of the icon tile's gradient.
    pub const fn brand_deep(self) -> Rgb {
        match self {
            Product::Pdf => INK,
            Product::Academic => [0x26, 0x10, 0x3a],
        }
    }

    /// The interface accent colours of this product in the light or dark theme.
    pub const fn accent(self, dark: bool) -> Accent {
        match (self, dark) {
            (Product::Pdf, false) => Accent {
                accent: VERMILION,
                accent_text: [0xa8, 0x32, 0x1c],
                accent_soft: [0xf7, 0xe1, 0xdc],
                selected: [0xf3, 0xdb, 0xd3],
                on_accent: [0xff, 0xff, 0xff],
            },
            (Product::Pdf, true) => Accent {
                accent: VERMILION,
                accent_text: [0xf2, 0x84, 0x6d],
                accent_soft: [0x3a, 0x20, 0x1b],
                selected: [0x45, 0x26, 0x20],
                on_accent: [0xff, 0xff, 0xff],
            },
            (Product::Academic, false) => Accent {
                accent: [0x5b, 0x2a, 0x78],
                accent_text: [0x5b, 0x2a, 0x78],
                accent_soft: [0xef, 0xe7, 0xf4],
                selected: [0xe6, 0xda, 0xee],
                on_accent: [0xff, 0xff, 0xff],
            },
            (Product::Academic, true) => Accent {
                accent: [0x9a, 0x55, 0xc0],
                accent_text: [0xcd, 0xb0, 0xe2],
                accent_soft: [0x2f, 0x22, 0x38],
                selected: [0x3a, 0x28, 0x48],
                on_accent: [0xff, 0xff, 0xff],
            },
        }
    }

    /// The window title for a build of `version`: the product name, then the release label when
    /// the build is not a stable release ("Panopage Beta").
    pub fn window_title(self, version: &str) -> String {
        match Release::of(version).badge() {
            Some(badge) => format!("{} {badge}", self.name()),
            None => self.name().to_owned(),
        }
    }
}

/// A product's interface accent in one theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Accent {
    /// Primary buttons, focus rings, the active tab marker, sliders, progress.
    pub accent: Rgb,
    /// Links and accent-coloured text (meets 4.5:1 on the theme's panels).
    pub accent_text: Rgb,
    /// A soft wash behind an accent control (selected toggle, hovered primary item).
    pub accent_soft: Rgb,
    /// Selected rows and text selection.
    pub selected: Rgb,
    /// Text and icons drawn on [`Accent::accent`]: white in both themes, so the dark theme's
    /// accent is a mid tone that keeps 4.5:1 with white and 3:1 with the dark panels.
    pub on_accent: Rgb,
}

/// Neutral surfaces both products share, so the two apps look like one family.
pub mod neutral {
    use super::Rgb;

    /// Light theme panels: a lighter sheet of the brand's paper.
    pub const LIGHT_PANEL: Rgb = [0xf7, 0xf4, 0xee];
    /// Light theme window background behind panels (the desk the pages lie on).
    pub const LIGHT_CANVAS: Rgb = [0xe7, 0xe2, 0xd7];
    /// Dark theme panels: the brand's ink.
    pub const DARK_PANEL: Rgb = [0x1b, 0x1f, 0x27];
    /// Dark theme window background behind panels.
    pub const DARK_CANVAS: Rgb = [0x12, 0x14, 0x19];
}

/// Every neutral colour of one theme. Both products draw their chrome from the same set, so the
/// two apps differ only in their accent ([`Product::accent`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Surfaces {
    /// Title and tab strip.
    pub titlebar: Rgb,
    /// Toolbars, the mode bar and side panels.
    pub chrome: Rgb,
    /// Panels and pages of the app's own forms.
    pub panel: Rgb,
    /// The window background behind panels and the document area behind PDF pages.
    pub canvas: Rgb,
    /// Cards and dialogs drawn on a panel.
    pub card: Rgb,
    /// Outlines of fields, cards and controls.
    pub border: Rgb,
    /// Hairlines between sections.
    pub divider: Rgb,
    /// Body text.
    pub text: Rgb,
    /// Secondary text: hints, captions, metadata (4.5:1 on panels).
    pub text_muted: Rgb,
    /// Placeholders and disabled text (4.5:1 on panels, for small type).
    pub text_faint: Rgb,
    /// Monochrome icons.
    pub icon: Rgb,
    /// The wash behind a hovered control.
    pub hover: Rgb,
    /// The wash behind a pressed control.
    pub pressed: Rgb,
    /// Text field background.
    pub field: Rgb,
}

/// The neutral surfaces of the light (`dark == false`) or dark theme.
pub const fn surfaces(dark: bool) -> Surfaces {
    // Warm paper and ink, from the Panopage brand (ink #1B1F27, paper #F2EEE5): the chrome is
    // paper-toned and quiet so the pages, and the vermilion accent, are what stands out.
    if dark {
        Surfaces {
            titlebar: [0x16, 0x19, 0x20],
            chrome: [0x16, 0x19, 0x20],
            panel: neutral::DARK_PANEL,
            canvas: neutral::DARK_CANVAS,
            card: [0x23, 0x28, 0x33],
            border: [0x34, 0x39, 0x44],
            divider: [0x2a, 0x2e, 0x37],
            text: [0xec, 0xe8, 0xdf],
            text_muted: [0xa9, 0xa5, 0x9b],
            text_faint: [0x9a, 0x96, 0x8d],
            icon: [0xd2, 0xce, 0xc4],
            hover: [0x26, 0x2b, 0x34],
            pressed: [0x2f, 0x34, 0x3e],
            field: [0x12, 0x15, 0x1b],
        }
    } else {
        Surfaces {
            titlebar: PAPER,
            chrome: PAPER,
            panel: neutral::LIGHT_PANEL,
            canvas: neutral::LIGHT_CANVAS,
            card: [0xff, 0xff, 0xff],
            border: [0xd6, 0xcf, 0xc0],
            divider: [0xe3, 0xdd, 0xd0],
            text: INK,
            text_muted: [0x5c, 0x5a, 0x55],
            text_faint: [0x66, 0x62, 0x5a],
            icon: [0x3a, 0x3d, 0x45],
            hover: [0xec, 0xe7, 0xdc],
            pressed: [0xe0, 0xda, 0xcd],
            field: [0xff, 0xff, 0xff],
        }
    }
}

/// What a message, badge or problem is about. Each tone has a text colour and a soft wash.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tone {
    /// Neutral information.
    Neutral,
    /// Something in progress or worth knowing (uses the product accent).
    Info,
    /// Finished without problems.
    Success,
    /// Finished, with something to check.
    Warning,
    /// Failed, or needs fixing before it can go on.
    Danger,
}

/// A tone's colours in one theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToneColours {
    /// Text and icons in this tone (4.5:1 on panels and on [`ToneColours::soft`]).
    pub text: Rgb,
    /// The wash behind a badge, banner or notification in this tone.
    pub soft: Rgb,
    /// A solid mark: a status dot, the edge of a notification (3:1 on panels).
    pub solid: Rgb,
}

impl Tone {
    /// All tones, in order of severity.
    pub const ALL: [Tone; 5] = [Tone::Neutral, Tone::Info, Tone::Success, Tone::Warning, Tone::Danger];

    /// This tone's colours for `product` in the light or dark theme. Only [`Tone::Info`] differs
    /// between the products: it is the product accent.
    pub const fn colours(self, product: Product, dark: bool) -> ToneColours {
        match (self, dark) {
            (Tone::Neutral, false) => ToneColours { text: [0x4a, 0x4a, 0x52], soft: [0xee, 0xee, 0xf1], solid: [0x76, 0x76, 0x7e] },
            (Tone::Neutral, true) => ToneColours { text: [0xc8, 0xc8, 0xcf], soft: [0x34, 0x34, 0x3a], solid: [0x8c, 0x8c, 0x94] },
            (Tone::Info, _) => {
                let a = product.accent(dark);
                ToneColours { text: a.accent_text, soft: a.accent_soft, solid: a.accent }
            }
            (Tone::Success, false) => ToneColours { text: [0x1d, 0x6b, 0x3a], soft: [0xe3, 0xf3, 0xe8], solid: [0x2e, 0x8b, 0x4f] },
            (Tone::Success, true) => ToneColours { text: [0x8f, 0xd6, 0xa7], soft: [0x1d, 0x33, 0x25], solid: [0x4c, 0xb0, 0x72] },
            (Tone::Warning, false) => ToneColours { text: [0x85, 0x4d, 0x0e], soft: [0xfb, 0xf0, 0xd9], solid: [0xc0, 0x7a, 0x12] },
            (Tone::Warning, true) => ToneColours { text: [0xf0, 0xc2, 0x7a], soft: [0x3b, 0x2f, 0x1a], solid: [0xd9, 0x9a, 0x3a] },
            (Tone::Danger, false) => ToneColours { text: [0xa3, 0x1f, 0x1f], soft: [0xfb, 0xe5, 0xe4], solid: [0xc8, 0x36, 0x2e] },
            (Tone::Danger, true) => ToneColours { text: [0xf3, 0xa5, 0x9f], soft: [0x40, 0x22, 0x22], solid: [0xe0, 0x5a, 0x50] },
        }
    }
}

/// Control and layout sizes, in logical pixels, shared by both products' workspaces.
pub mod size {
    /// The height of buttons, fields and toolbar controls (also the minimum hit target).
    pub const CONTROL: f32 = 28.0;
    /// The height of a primary call to action on a page or empty state.
    pub const CONTROL_LARGE: f32 = 34.0;
    /// The height of a workspace toolbar.
    pub const TOOLBAR: f32 = 44.0;
    /// The height of the status bar.
    pub const STATUS_BAR: f32 = 26.0;
    /// The width of the navigation rail when it shows labels.
    pub const NAV_RAIL: f32 = 184.0;
    /// The width of the navigation rail when collapsed to its marks.
    pub const NAV_RAIL_COMPACT: f32 = 52.0;
    /// Below this window width a workspace collapses its navigation rail and stacks panes.
    pub const COMPACT_WIDTH: f32 = 1100.0;
    /// The narrowest a resizable side panel may become.
    pub const PANEL_MIN: f32 = 220.0;
    /// The widest a resizable side panel may become.
    pub const PANEL_MAX: f32 = 520.0;
    /// The width of a focus ring.
    pub const FOCUS_RING: f32 = 2.0;
}

/// Motion: how long the interface's own transitions take, in seconds. Both products honour the
/// system's reduced-motion setting by skipping them.
pub mod motion {
    /// Hover and press washes.
    pub const FAST: f32 = 0.12;
    /// Panels opening and closing.
    pub const PANEL: f32 = 0.18;
    /// How long a notification stays before it fades (errors stay until dismissed).
    pub const NOTICE_SECS: f32 = 6.0;
}

/// Corner radii, in logical pixels.
pub mod radius {
    /// Badges, tags, small chips.
    pub const SMALL: u8 = 4;
    /// Buttons, fields, menus, toolbar controls.
    pub const CONTROL: u8 = 6;
    /// Cards, panels, popovers.
    pub const CARD: u8 = 8;
    /// Dialogs and windows drawn by the app.
    pub const DIALOG: u8 = 10;
    /// Side panels and the floating tool bar, which float on the page area as sheets.
    pub const SHEET: u8 = 14;
}

/// The spacing scale, in logical pixels: every margin and gap is one of these.
pub mod space {
    pub const XS: f32 = 4.0;
    pub const S: f32 = 8.0;
    pub const M: f32 = 12.0;
    pub const L: f32 = 16.0;
    pub const XL: f32 = 24.0;
    pub const XXL: f32 = 32.0;
}

/// Type sizes, in points: Inter for the interface, JetBrains Mono for code and logs.
pub mod text {
    pub const SMALL: f32 = 12.0;
    pub const BODY: f32 = 13.0;
    pub const HEADING: f32 = 15.0;
    pub const TITLE: f32 = 20.0;
    pub const DISPLAY: f32 = 28.0;
}

/// What kind of release a build is, from its version (`CARGO_PKG_VERSION`). CI sets beta builds
/// to `X.Y.Z-beta.N` (`cargo xtask version set`, packaging/release-tag.sh) and stable releases
/// to `X.Y.Z`; anything else is a local or development build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Release {
    /// `X.Y.Z`: a stable release.
    Stable,
    /// `X.Y.Z-beta.N`: a beta from the `beta` branch.
    Beta(Option<u32>),
    /// Any other pre-release or build label: a development build.
    Development,
}

impl Release {
    /// The release kind of `version`.
    pub fn of(version: &str) -> Release {
        let core = version.split('+').next().unwrap_or(version);
        let Some((_, pre)) = core.split_once('-') else {
            return if version.contains('+') { Release::Development } else { Release::Stable };
        };
        match pre.strip_prefix("beta") {
            Some("") => Release::Beta(None),
            Some(rest) => match rest.strip_prefix('.').map(str::parse::<u32>) {
                Some(Ok(n)) => Release::Beta(Some(n)),
                _ => Release::Development,
            },
            None => Release::Development,
        }
    }

    /// The badge shown beside the product name, in the window title, the About window and the
    /// home page: none for a stable release. Badges are drawn in [`GOLD`] in both products.
    pub fn badge(self) -> Option<&'static str> {
        match self {
            Release::Stable => None,
            Release::Beta(_) => Some("Beta"),
            Release::Development => Some("Development build"),
        }
    }

    /// The update channel a copy of this release follows until its user picks one: a beta
    /// follows the beta channel (`true`), so that it is offered the next beta. On the stable
    /// channel a beta is never offered anything until a newer stable release, which is how
    /// installed betas used to say "up to date" while newer betas were out.
    pub fn follows_betas_by_default(self) -> bool {
        matches!(self, Release::Beta(_))
    }
}

/// `version` as people read it: `0.19.0`, `0.19.0 Beta 3`, or the version unchanged for a
/// development build.
pub fn display_version(version: &str) -> String {
    match Release::of(version) {
        Release::Beta(Some(n)) => format!("{} Beta {n}", version.split('-').next().unwrap_or(version)),
        Release::Beta(None) => format!("{} Beta", version.split('-').next().unwrap_or(version)),
        Release::Stable | Release::Development => version.to_owned(),
    }
}

#[cfg(test)]
mod tests;
