//! The shared components. Each one reads the [`Palette`] of the product the app installed, so the
//! same call draws a vermilion control in Panopage and a purple one in PSG Academic PDF.

use egui::{CornerRadius, Response, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, vec2};
use psg_brand::{Tone, radius, size, text};

use crate::fonts;
use crate::palette::Palette;

/// The four kinds of button. A screen has at most one [`ButtonKind::Primary`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonKind {
    /// The main action of a screen: white text on the accent.
    Primary,
    /// Every other action: outlined.
    Secondary,
    /// Low-emphasis actions in toolbars and lists: accent text, no outline until hovered.
    Ghost,
    /// Actions that discard or delete: red text, outlined.
    Danger,
}

/// A large button for the call to action of a page or empty state.
pub fn button_large(ui: &mut Ui, kind: ButtonKind, label: impl Into<String>) -> Response {
    ui.add(button_widget(ui, kind, label, size::CONTROL_LARGE))
}

/// The egui button behind [`button`], for callers that need `add_enabled` or `add_sized`.
pub fn button_widget(ui: &Ui, kind: ButtonKind, label: impl Into<String>, height: f32) -> egui::Button<'static> {
    let p = Palette::of(ui);
    let label = label.into();
    let r = CornerRadius::same(radius::CONTROL);
    let min = vec2(height * 2.0, height);
    match kind {
        ButtonKind::Primary => egui::Button::new(RichText::new(label).font(fonts::semibold(text::BODY)).color(p.on_accent))
            .fill(p.accent)
            .stroke(Stroke::NONE)
            .corner_radius(r)
            .min_size(min),
        ButtonKind::Secondary => egui::Button::new(RichText::new(label).font(fonts::medium(text::BODY)).color(p.text))
            .fill(p.field)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(r)
            .min_size(min),
        ButtonKind::Ghost => egui::Button::new(RichText::new(label).font(fonts::medium(text::BODY)).color(p.text))
            .frame(false)
            .corner_radius(r)
            .min_size(vec2(0.0, height)),
        ButtonKind::Danger => egui::Button::new(RichText::new(label).font(fonts::medium(text::BODY)).color(p.tone(Tone::Danger).text))
            .fill(p.field)
            .stroke(Stroke::new(1.0, p.tone(Tone::Danger).solid))
            .corner_radius(r)
            .min_size(min),
    }
}

/// The font of a [`pill_button`]'s label. The app lays the label out in this font (with
/// [`egui::Color32::PLACEHOLDER`] as its colour, so the button picks the colour), in whatever
/// text direction its language needs, and hands the galley to [`pill_button`].
pub fn pill_font() -> egui::FontId {
    fonts::medium(12.5)
}

/// The font of a [`ghost_button`]'s label, laid out by the app as for [`pill_font`].
pub fn ghost_font() -> egui::FontId {
    fonts::medium(13.0)
}

/// The rounded pill button of dialogs and bars: `primary` fills with the accent (white text),
/// otherwise a card with a hairline border. `label` is the laid-out label (see [`pill_font`]) and
/// `name` its text for assistive technology. When `marked` it is the keyboard's choice: it takes
/// egui focus (so assistive tech follows it) and shows a ring in the accent around the pill.
pub fn pill_button(ui: &mut Ui, label: std::sync::Arc<egui::Galley>, name: &str, primary: bool, marked: bool) -> Response {
    let p = Palette::of(ui);
    let text_color = if primary { p.on_accent } else { p.text };
    let w = label.size().x;
    let (rect, resp) = ui.allocate_exact_size(vec2(w + 26.0, 28.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), name));
    let press = crate::press::Press::track(ui, &resp);
    let (fill, stroke) = if primary {
        (press.fill(p.accent, p.accent_text, p.accent.lerp_to_gamma(egui::Color32::BLACK, 0.22)), Stroke::NONE)
    } else {
        (press.fill(p.card, p.hover, p.pressed), Stroke::new(1.0, p.border))
    };
    ui.painter().rect(rect, CornerRadius::same(14), fill, stroke, StrokeKind::Inside);
    if marked {
        resp.request_focus();
        ui.painter().rect_stroke(rect.expand(2.0), CornerRadius::same(16), Stroke::new(2.0, p.accent), StrokeKind::Outside);
    }
    let body = rect.translate(press.offset());
    ui.painter().galley(body.center() - label.size() / 2.0, label, text_color);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// An icon and a label, transparent until the pointer comes over it, `height` tall. `label` is
/// the laid-out label (see [`ghost_font`]) and `name` its text for assistive technology; `icon`
/// paints the app's icon into the 18-point square it is given, in the colour it is given.
pub fn ghost_button(
    ui: &mut Ui,
    label: std::sync::Arc<egui::Galley>,
    name: &str,
    height: f32,
    icon: impl FnOnce(&Ui, egui::Rect, egui::Color32),
) -> Response {
    let p = Palette::of(ui);
    let w = label.size().x;
    let (rect, resp) = ui.allocate_exact_size(vec2(w + 38.0, height), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), name));
    let press = crate::press::Press::track(ui, &resp);
    press.wash(ui, rect, 6, false);
    let body = rect.translate(press.offset());
    icon(ui, egui::Rect::from_min_size(body.min + vec2(6.0, (height - 18.0) / 2.0), vec2(18.0, 18.0)), p.icon);
    ui.painter().galley(body.left_center() + vec2(30.0, -label.size().y / 2.0), label, p.text);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The text size of [`mode_tab`], which the menu titles beside the tabs share.
pub const MODE_TAB_SIZE: f32 = 13.5;
/// The height of [`mode_tab`], whose label is centred in it.
pub const MODE_TAB_HEIGHT: f32 = 48.0;

/// A mode-bar tab: its name, semibold with an accent underline when `active`, muted otherwise.
pub fn mode_tab(ui: &mut Ui, label: &str, active: bool) -> Response {
    let p = Palette::of(ui);
    let font = if active { fonts::semibold(MODE_TAB_SIZE) } else { fonts::medium(MODE_TAB_SIZE) };
    let w = ui.fonts_mut(|f| f.layout_no_wrap(label.to_owned(), font.clone(), p.text).size().x);
    let (rect, resp) = ui.allocate_exact_size(vec2(w + 22.0, MODE_TAB_HEIGHT), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), active, label));
    let press = crate::press::Press::track(ui, &resp);
    let well = rect.shrink2(vec2(2.0, 9.0));
    if active {
        if press.down > 0.01 {
            ui.painter().rect_filled(well, CornerRadius::same(6), p.pressed.gamma_multiply(press.down));
        }
    } else {
        press.wash(ui, well, 6, false);
    }
    let body = rect.translate(press.offset());
    ui.painter().text(body.center(), egui::Align2::CENTER_CENTER, label, font, if active { p.text } else { p.text_muted });
    if active {
        let r = egui::Rect::from_min_max(rect.left_bottom() + vec2(10.0, -2.0), rect.right_bottom() - vec2(10.0, 0.0));
        ui.painter().rect_filled(r, CornerRadius { nw: 1, ne: 1, sw: 0, se: 0 }, p.accent);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The height of a [`mode_pill`]'s filled well, centred in a [`MODE_TAB_HEIGHT`] row.
pub const MODE_PILL_HEIGHT: f32 = 34.0;

/// The gap between two [`mode_pill`]s in a bar.
pub const MODE_PILL_GAP: f32 = 2.0;

/// The font of a [`mode_pill`]'s label: semibold for the current mode, medium otherwise. The app
/// lays the label out in it (with [`egui::Color32::PLACEHOLDER`] as its colour, so the pill picks
/// the colour), in whatever text direction its language needs.
pub fn mode_pill_font(active: bool) -> egui::FontId {
    if active { fonts::semibold(MODE_TAB_SIZE) } else { fonts::medium(MODE_TAB_SIZE) }
}

/// Width a [`mode_pill`] takes for `label`: padding, the icon, the gap and the (semibold) label,
/// or the padding and the icon alone without `show_label`. The same for the current mode and the
/// others, so the bar does not shift when the mode changes.
pub fn mode_pill_width(ui: &Ui, label: &str, show_label: bool) -> f32 {
    if !show_label {
        return 14.0 + 16.0 + 14.0;
    }
    let p = Palette::of(ui);
    let w = ui.fonts_mut(|f| f.layout_no_wrap(label.to_owned(), fonts::semibold(MODE_TAB_SIZE), p.text).size().x);
    (14.0 + 16.0 + 7.0 + w + 14.0).ceil()
}

/// One of the mode bar's modes, as a pill with an icon: the current mode sits in the well of
/// [`Palette::active`], the others are transparent until the pointer comes over them. `label` is
/// the laid-out label (see [`mode_pill_font`]) and `name` its text, for assistive technology and,
/// without `show_label` (a bar too narrow for every name), for the tooltip of a pill that is its
/// icon alone. `icon` paints the app's icon into the 16-point square it is given, in the colour it
/// is given.
pub fn mode_pill(
    ui: &mut Ui,
    label: std::sync::Arc<egui::Galley>,
    name: &str,
    active: bool,
    show_label: bool,
    icon: impl FnOnce(&Ui, egui::Rect, egui::Color32),
) -> Response {
    let p = Palette::of(ui);
    let (fill, glyph, text) = if active { p.active() } else { (egui::Color32::TRANSPARENT, p.icon, p.text_muted) };
    let (rect, resp) = ui.allocate_exact_size(vec2(mode_pill_width(ui, name, show_label), MODE_TAB_HEIGHT), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), active, name));
    let press = crate::press::Press::track(ui, &resp);
    let well = egui::Rect::from_center_size(rect.center(), vec2(rect.width(), MODE_PILL_HEIGHT));
    if active {
        ui.painter().rect_filled(well, CornerRadius::same(9), fill);
    } else {
        press.wash(ui, well, 9, false);
    }
    let body = well.translate(press.offset());
    if !show_label {
        icon(ui, egui::Rect::from_center_size(body.center(), Vec2::splat(16.0)), glyph);
        return resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(name);
    }
    let icon_rect = egui::Rect::from_center_size(egui::pos2(body.left() + 14.0 + 8.0, body.center().y), Vec2::splat(16.0));
    icon(ui, icon_rect, glyph);
    let text_pos = egui::pos2(icon_rect.right() + 7.0, body.center().y - label.size().y / 2.0);
    ui.painter().galley(text_pos, label, text);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A search-field lookalike, `width` wide, that opens the app's search (a command palette) when
/// clicked: a magnifier painted by `icon` into the 16-point square it is given, in the colour it is
/// given, then `placeholder` laid out in `direction` and elided (with the whole text as a tooltip)
/// before `shortcut`, the key that opens the search too, so a long translation never runs under it.
pub fn search_box(
    ui: &mut Ui,
    placeholder: &str,
    direction: egui::epaint::text::TextDirection,
    shortcut: String,
    width: f32,
    icon: impl FnOnce(&Ui, egui::Rect, egui::Color32),
) -> Response {
    let p = Palette::of(ui);
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 32.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), placeholder));
    let press = crate::press::Press::track(ui, &resp);
    let fill = press.fill(p.field, p.hover, p.pressed);
    let edge = p.border.lerp_to_gamma(p.text_muted, press.hover * 0.35);
    ui.painter().rect(rect, CornerRadius::same(16), fill, Stroke::new(1.0, edge), StrokeKind::Inside);
    icon(ui, egui::Rect::from_min_size(rect.min + vec2(10.0, 8.0), vec2(16.0, 16.0)), p.text_muted);
    let shortcut = ui.painter().layout_no_wrap(shortcut, fonts::regular(11.5), p.text_faint);
    let shortcut_pos = rect.right_center() - vec2(12.0 + shortcut.size().x, shortcut.size().y * 0.5);
    // Reserve the measured shortcut width in every language; long translations are elided
    // within the remaining space rather than painted underneath the shortcut.
    let text_right = (shortcut_pos.x - 10.0).max(rect.left());
    let text_left = (rect.left() + 34.0).min(text_right);
    let text_rect = egui::Rect::from_min_max(egui::pos2(text_left, rect.top()), egui::pos2(text_right, rect.bottom()));
    let mut job = egui::text::LayoutJob::simple_singleline(placeholder.to_owned(), fonts::regular(13.0), p.text_faint);
    job.direction = direction;
    job.wrap = egui::text::TextWrapping { max_width: text_rect.width(), max_rows: 1, break_anywhere: true, ..Default::default() };
    let text = ui.fonts_mut(|f| f.layout_job(job));
    let elided = text.elided;
    ui.painter().with_clip_rect(text_rect).galley(egui::pos2(text_left, rect.center().y - text.size().y * 0.5), text, p.text_faint);
    ui.painter().with_clip_rect(rect).galley(shortcut_pos, shortcut, p.text_faint);
    let resp = resp.on_hover_cursor(egui::CursorIcon::Text);
    if elided { resp.on_hover_text(placeholder) } else { resp }
}

/// A pill button with an icon and a label, 30 tall: `primary` fills with the accent (white text
/// and icon), otherwise a card with a hairline border. `icon` paints the app's icon into the
/// 16-point square it is given, in the colour it is given.
pub fn icon_pill(ui: &mut Ui, label: &str, primary: bool, icon: impl FnOnce(&Ui, egui::Rect, egui::Color32)) -> Response {
    let p = Palette::of(ui);
    let font = fonts::medium(12.5);
    let w = ui.fonts_mut(|f| f.layout_no_wrap(label.to_owned(), font.clone(), p.text).size().x);
    let (rect, resp) = ui.allocate_exact_size(vec2(w + 46.0, 30.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
    let press = crate::press::Press::track(ui, &resp);
    let (fill, stroke, text) = if primary {
        (press.fill(p.accent, p.accent_text, p.accent.lerp_to_gamma(egui::Color32::BLACK, 0.22)), Stroke::NONE, p.on_accent)
    } else {
        (press.fill(p.card, p.hover, p.pressed), Stroke::new(1.0, p.border), p.text)
    };
    ui.painter().rect(rect, CornerRadius::same(15), fill, stroke, StrokeKind::Inside);
    let body = rect.translate(press.offset());
    icon(ui, egui::Rect::from_min_size(body.min + vec2(12.0, 7.0), vec2(16.0, 16.0)), text);
    ui.painter().text(body.left_center() + vec2(34.0, 0.0), egui::Align2::LEFT_CENTER, label, font, text);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Corner radius of a checkbox's box. With the controls' radius (`radius::CONTROL`, 6) egui's
/// 14 px box is a circle, the shape of a radio button, and a dialog may have both.
const CHECKBOX_RADIUS: u8 = 3;

/// A checkbox whose box is an outlined rounded square, never mistaken for a radio button. Every
/// checkbox goes through here: clippy.toml disallows `ui.checkbox` and `egui::Checkbox`.
pub fn checkbox<'a>(checked: &'a mut bool, atoms: impl egui::IntoAtoms<'a>) -> impl egui::Widget + 'a {
    #[expect(clippy::disallowed_methods, reason = "the one place that styles the box")]
    let widget = egui::Checkbox::new(checked, atoms);
    toggle(widget, Some(CHECKBOX_RADIUS))
}

/// [`checkbox`] without a label, such as the selection box on a page thumbnail.
pub fn checkbox_without_text(checked: &mut bool) -> impl egui::Widget + '_ {
    #[expect(clippy::disallowed_methods, reason = "the one place that styles the box")]
    let widget = egui::Checkbox::without_text(checked);
    toggle(widget, Some(CHECKBOX_RADIUS))
}

/// A radio button with an outline and a fill, like [`checkbox`]. Every radio button goes through
/// here or [`radio_value`]: clippy.toml disallows `ui.radio`, `ui.radio_value` and
/// `egui::RadioButton`.
pub fn radio<'a>(selected: bool, atoms: impl egui::IntoAtoms<'a>) -> impl egui::Widget + 'a {
    #[expect(clippy::disallowed_methods, reason = "the one place that styles the circle")]
    let widget = egui::RadioButton::new(selected, atoms);
    toggle(widget, None)
}

/// [`radio`] selected while `*current == alternative`; a click selects it (`Ui::radio_value`).
pub fn radio_value<'a, V: PartialEq>(ui: &mut Ui, current: &mut V, alternative: V, atoms: impl egui::IntoAtoms<'a>) -> Response {
    let mut response = ui.add(radio(*current == alternative, atoms));
    if response.clicked() && *current != alternative {
        *current = alternative;
        response.mark_changed();
    }
    response
}

/// The outline of an unticked checkbox or radio button whose stroke is `stroke`: the plain
/// hairline border is mixed toward the muted text, 3:1 or more on cards and panels in both themes
/// (a control's edge, WCAG 1.4.11); an outline the caller chose is kept.
pub(crate) fn toggle_outline(p: &Palette, stroke: egui::Color32) -> egui::Color32 {
    if stroke == p.border { p.border.lerp_to_gamma(p.text_muted, 0.75) } else { stroke }
}

/// The box of a checkbox or the circle of a radio button. egui draws it with the widgets' visuals
/// and has no style of its own for it, so it is set in a scope around the widget, keeping what
/// the caller set (dialogs and search panels already outline theirs):
/// - an outline, darker on hover;
/// - on the light theme, the plain fill (`Palette::hover`), as dialogs have: the field colour is
///   the panels' white, so the box would vanish;
/// - for a checkbox, a corner radius small enough to keep the box square.
fn toggle<'a>(widget: impl egui::Widget + 'a, radius: Option<u8>) -> impl egui::Widget + 'a {
    move |ui: &mut Ui| {
        ui.scope(|ui| {
            let p = Palette::of(ui);
            let w = &mut ui.visuals_mut().widgets;
            if let Some(radius) = radius {
                for v in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
                    v.corner_radius = CornerRadius::same(radius);
                }
            }
            if !p.dark && w.inactive.bg_fill == p.field {
                w.inactive.bg_fill = p.hover;
            }
            if w.inactive.bg_stroke.is_empty() {
                w.inactive.bg_stroke = Stroke::new(1.0, p.border);
            }
            // The hairline border all but vanishes on a card or a panel (1.3:1 on the dark theme,
            // 1.5:1 on the light one), so an unticked box or radio showed little more than its
            // label; its outline is mixed toward the muted text until it stands out at 3:1, as a
            // control's edge should (UI-032, UI-041).
            w.inactive.bg_stroke.color = toggle_outline(&p, w.inactive.bg_stroke.color);
            if w.hovered.bg_stroke.is_empty() {
                w.hovered.bg_stroke = Stroke::new(1.0, p.text_muted);
            }
            ui.add(widget)
        })
        .inner
    }
}
