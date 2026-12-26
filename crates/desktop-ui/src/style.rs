//! The egui style of both themes, from the tokens.
//!
//! [`apply`] writes the paper frame for one palette: the product's accent and the shared neutrals,
//! radii, spacing, text sizes, shadows and focus ring, every number from [`metrics`]. [`install`]
//! applies it to egui's light and dark styles and remembers the product for [`crate::Palette::of`].
//! The window follows the system's light or dark setting live (egui's `ThemePreference::System`);
//! an app that offers a manual choice calls [`set_theme`].

use egui::{Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle, Visuals};
use psg_brand::{Product, size};

use crate::palette::Palette;

fn product_id() -> egui::Id {
    egui::Id::unique("psg-desktop-ui-product")
}

/// The product whose style is installed in `ctx` (Panopage before [`install`]).
pub fn product(ctx: &egui::Context) -> Product {
    ctx.data(|d| d.get_temp::<Product>(product_id())).unwrap_or(Product::Pdf)
}

/// The theme a person chose: follow the system, or always light or dark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeChoice {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeChoice {
    /// All choices, in the order a menu offers them.
    pub const ALL: [ThemeChoice; 3] = [ThemeChoice::System, ThemeChoice::Light, ThemeChoice::Dark];

    /// The stable name saved in settings files.
    pub const fn key(self) -> &'static str {
        match self {
            ThemeChoice::System => "system",
            ThemeChoice::Light => "light",
            ThemeChoice::Dark => "dark",
        }
    }

    /// The choice saved as `key`; anything unknown follows the system.
    pub fn from_key(key: &str) -> Self {
        match key.trim() {
            "light" => ThemeChoice::Light,
            "dark" => ThemeChoice::Dark,
            _ => ThemeChoice::System,
        }
    }
}

/// Follow the system, or pin light or dark.
pub fn set_theme(ctx: &egui::Context, choice: ThemeChoice) {
    ctx.set_theme(match choice {
        ThemeChoice::System => egui::ThemePreference::System,
        ThemeChoice::Light => egui::ThemePreference::Light,
        ThemeChoice::Dark => egui::ThemePreference::Dark,
    });
}

/// Remember `product` for [`crate::Palette::of`] without touching the style, for an app that
/// writes its own egui style from the same tokens (Panopage).
pub fn remember_product(ctx: &egui::Context, product: Product) {
    ctx.data_mut(|d| d.insert_temp(product_id(), product));
}

/// Install `product`'s style for both themes. A desktop that reports no theme gets light.
///
/// The components draw with the [`crate::fonts::MEDIUM`] and [`crate::fonts::SEMIBOLD`] families,
/// so the app installs [`crate::fonts::definitions`] (or a superset with those two families)
/// before the first frame.
pub fn install(ctx: &egui::Context, product: Product) {
    ctx.data_mut(|d| d.insert_temp(product_id(), product));
    ctx.options_mut(|o| o.fallback_theme = egui::Theme::Light);
    for (theme, dark) in [(egui::Theme::Light, false), (egui::Theme::Dark, true)] {
        ctx.style_mut_of(theme, |style| apply(style, &Palette::new(product, dark)));
    }
    // The shared icons are SVGs (`crate::icons`); installing twice is a no-op.
    egui_extras::install_image_loaders(ctx);
}

/// Every number [`apply`] writes into egui's style, in one place.
///
/// Each takes a `psg_brand` token where the paper frame matches one. The rest are the frame's own
/// values, kept as they shipped in Panopage: they are listed, with why, under "Exceptions" in
/// `docs/design-system.md`.
pub mod metrics {
    use psg_brand::{radius, space, text};

    /// Dialog and window corners.
    pub const WINDOW_RADIUS: u8 = radius::DIALOG;
    /// Menu and popup corners.
    pub const MENU_RADIUS: u8 = radius::CARD;
    /// Stock widget corners (buttons, fields, combo boxes).
    pub const CONTROL_RADIUS: u8 = radius::CONTROL;

    /// Space between widgets, across and down.
    pub const ITEM_SPACING: [f32; 2] = [space::S, space::S - 2.0];
    /// Padding inside a stock button. Exception: 5 pt down where the token gives 4, so a 13 pt
    /// label sits centred in the 28 pt control.
    pub const BUTTON_PADDING: [f32; 2] = [space::M - 2.0, 5.0];
    /// Padding inside a menu. Exception: 6 pt, between XS and S, which the menus were laid out to.
    pub const MENU_MARGIN: i8 = 6;

    /// Scroll bar width where it takes room, and the slim floating one.
    pub const SCROLL_BAR_WIDTH: f32 = space::S;
    /// Exception: the floating bar is a 3 pt rule.
    pub const SCROLL_FLOATING_WIDTH: f32 = 3.0;

    /// Body and button text.
    pub const BODY: f32 = text::BODY;
    /// Exception: egui's `Small` is 11 pt (the scale's SMALL is 12): captions under controls.
    pub const SMALL: f32 = 11.0;
    /// Exception: egui's `Heading` is 17 pt semibold, between HEADING (15) and TITLE (20): dialog
    /// titles.
    pub const HEADING: f32 = 17.0;

    /// Window shadow: offset down, blur, and its black at rest in light and dark. Exception: a
    /// deeper shadow than the palette's, which the paper frame's dialogs float on.
    pub const WINDOW_SHADOW: ([i8; 2], u8) = ([0, 8], 28);
    pub const WINDOW_SHADOW_ALPHA: [u8; 2] = [38, 110];
    /// Popup and menu shadow, as [`WINDOW_SHADOW`].
    pub const POPUP_SHADOW: ([i8; 2], u8) = ([0, 4], 16);
    pub const POPUP_SHADOW_ALPHA: [u8; 2] = [30, 90];

    /// Seconds before a tooltip shows.
    pub const TOOLTIP_DELAY: f32 = 0.35;
}

/// The type ramp the paper frame sets: egui's text styles it changes, and their fonts. Other
/// styles (monospace, named ones) keep what the app installed.
pub fn text_styles() -> [(TextStyle, FontId); 4] {
    let regular = |size| FontId::new(size, FontFamily::Proportional);
    let semibold = FontId::new(metrics::HEADING, FontFamily::Name(crate::fonts::SEMIBOLD.into()));
    [
        (TextStyle::Body, regular(metrics::BODY)),
        (TextStyle::Button, regular(metrics::BODY)),
        (TextStyle::Small, regular(metrics::SMALL)),
        (TextStyle::Heading, semibold),
    ]
}

/// Write the paper frame in palette `p` into `style`: paper and ink surfaces, controls with no
/// outline at rest, the accent for links and selected text, and the shape, spacing and type of
/// [`metrics`]. The one egui style of the design system; Panopage installs it through
/// `theme::apply`, which adds only the reading direction.
pub fn apply(style: &mut egui::Style, p: &Palette) {
    let mut v = if p.dark { Visuals::dark() } else { Visuals::light() };
    v.panel_fill = p.panel;
    v.window_fill = p.card;
    v.window_stroke = Stroke::new(1.0, p.border);
    v.extreme_bg_color = p.field;
    v.faint_bg_color = p.hover;
    v.selection.bg_fill = p.accent_soft;
    v.selection.stroke = Stroke::new(1.0, p.accent);
    v.hyperlink_color = p.accent_text;
    v.override_text_color = Some(p.text);
    v.warn_fg_color = p.tone(psg_brand::Tone::Warning).text;
    v.error_fg_color = p.tone(psg_brand::Tone::Danger).text;
    v.window_corner_radius = CornerRadius::same(metrics::WINDOW_RADIUS);
    v.menu_corner_radius = CornerRadius::same(metrics::MENU_RADIUS);
    let shade = |alpha: [u8; 2]| Color32::from_black_alpha(alpha[usize::from(p.dark)]);
    let (offset, blur) = metrics::WINDOW_SHADOW;
    v.window_shadow = egui::Shadow { offset, blur, spread: 0, color: shade(metrics::WINDOW_SHADOW_ALPHA) };
    let (offset, blur) = metrics::POPUP_SHADOW;
    v.popup_shadow = egui::Shadow { offset, blur, spread: 0, color: shade(metrics::POPUP_SHADOW_ALPHA) };
    let w = &mut v.widgets;
    for state in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        state.corner_radius = CornerRadius::same(metrics::CONTROL_RADIUS);
        state.fg_stroke.color = p.text;
    }
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.divider);
    w.inactive.weak_bg_fill = Color32::TRANSPARENT;
    w.inactive.bg_fill = p.field;
    w.inactive.bg_stroke = Stroke::NONE;
    w.hovered.weak_bg_fill = p.hover;
    w.hovered.bg_fill = p.hover;
    w.hovered.bg_stroke = Stroke::NONE;
    w.active.weak_bg_fill = p.pressed;
    w.active.bg_fill = p.pressed;
    // Keyboard focus is visible: egui draws a focused (or held) stock widget with the `active`
    // stroke, the accent focus ring.
    w.active.bg_stroke = focus_ring(p);
    w.open.weak_bg_fill = p.hover;
    // Stock buttons (menus, dialogs) use the same pointing hand as the custom chrome.
    v.interact_cursor = Some(egui::CursorIcon::PointingHand);
    // Crisper text at 100–150 % scaling (#76): glyphs sit on whole pixels instead of being
    // rendered at quarter-pixel offsets, which egui notes blurs them. In the light theme, a mild
    // gamma darkens the antialiased edges of dark text (egui's default is linear, which reads thin
    // and grey next to the system's text); the dark theme keeps egui's own curve.
    v.text_options.subpixel_binning = false;
    if !p.dark {
        v.text_options.color_transfer_function = egui::epaint::FontColorTransferFunction::Gamma(0.75);
    }
    style.visuals = v;
    let s = &mut style.spacing;
    s.item_spacing = metrics::ITEM_SPACING.into();
    s.button_padding = metrics::BUTTON_PADDING.into();
    s.menu_margin = egui::Margin::same(metrics::MENU_MARGIN);
    s.scroll.bar_width = metrics::SCROLL_BAR_WIDTH;
    s.scroll.floating = true;
    s.scroll.floating_width = metrics::SCROLL_FLOATING_WIDTH;
    s.scroll.foreground_color = true;
    // A calm handle: half-strength ink at rest over the area (still 3:1 on paper), firmer under
    // the pointer, and no track behind it.
    s.scroll.active_handle_opacity = 0.5;
    s.scroll.interact_handle_opacity = 0.7;
    s.scroll.active_background_opacity = 0.0;
    s.scroll.interact_background_opacity = 0.0;
    style.text_styles.extend(text_styles());
    style.interaction.tooltip_delay = metrics::TOOLTIP_DELAY;
}

/// The focus ring of `p`: the accent, 3:1 or more on cards, panels and the bar. On the dark theme
/// the vermilion itself is about 2.8:1 on a card, so the ring is the same vermilion lightened a
/// little toward the text until it reaches 3:1 (UI-13).
pub fn focus_ring(p: &Palette) -> Stroke {
    let colour = if p.dark { p.accent.lerp_to_gamma(p.text, 0.18) } else { p.accent };
    Stroke::new(size::FOCUS_RING, colour)
}

/// The colour of disabled text in `p`.
pub fn disabled(p: &Palette) -> Color32 {
    p.text_faint
}
