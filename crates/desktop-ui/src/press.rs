//! How a control answers the pointer: a soft wash eases in under it, and holding the button down
//! darkens the wash and drops the content one pixel, so a click reads as a key settling. Every
//! custom-drawn control (pill buttons, ghost buttons, icon buttons, rows) uses the same
//! [`Press`], so they all react alike.

use egui::{Color32, CornerRadius, Rect, Response, Vec2};

use crate::palette::Palette;

/// Hover and press amounts of one control, each from 0 (at rest) to 1 (fully hovered or held).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Press {
    pub hover: f32,
    pub down: f32,
}

impl Press {
    /// Follow `resp`: the hover amount eases towards 1 while the pointer is over it (or holding
    /// it), the press amount while the button is held. With animation off (the reduced-motion
    /// setting sets egui's animation time to 0) both are simply there.
    pub fn track(ui: &egui::Ui, resp: &Response) -> Self {
        let hot = resp.hovered() || resp.is_pointer_button_down_on();
        let ease = egui::emath::easing::quadratic_out;
        let animated = ui.ctx().global_style().animation_time > 0.0;
        let (hover, down) = if animated { (0.12, 0.06) } else { (0.0, 0.0) };
        Self {
            hover: ui.ctx().animate_bool_with_time_and_easing(resp.id.with("chrome-hover"), hot, hover, ease),
            down: ui.ctx().animate_bool_with_time_and_easing(resp.id.with("chrome-down"), resp.is_pointer_button_down_on(), down, ease),
        }
    }

    /// `rest`, blended towards `hover` as the pointer comes over and towards `pressed` as it holds.
    pub fn fill(self, rest: Color32, hover: Color32, pressed: Color32) -> Color32 {
        rest.lerp_to_gamma(hover, self.hover).lerp_to_gamma(pressed, self.down)
    }

    /// One pixel down at a full press.
    pub fn offset(self) -> Vec2 {
        Vec2::new(0.0, self.down)
    }

    /// The colour [`Self::wash`] paints. A selected row is a neutral well, a shade deeper than
    /// a pressed one; [`Self::wash`] marks it with an accent bar, so the selection is not a
    /// coloured background.
    pub fn wash_color(self, p: &Palette, selected: bool) -> Color32 {
        if selected {
            let well = p.hover.lerp_to_gamma(p.pressed, 0.7);
            self.fill(well, p.pressed, p.pressed.lerp_to_gamma(p.text, 0.06))
        } else {
            self.fill(Color32::TRANSPARENT, p.hover, p.pressed)
        }
    }

    /// Soft wash behind a row or control. A `selected` one also gets a short accent bar at its
    /// leading edge (the right edge in a right-to-left layout), which carries the selection by
    /// shape as well as by colour.
    pub fn wash(self, ui: &egui::Ui, rect: Rect, radius: impl Into<CornerRadius>, selected: bool) {
        let p = Palette::of(ui);
        let fill = self.wash_color(&p, selected);
        if fill.a() > 0 {
            ui.painter().rect_filled(rect, radius, fill);
        }
        if selected && rect.height() >= 12.0 {
            let rtl = ui.style().right_to_left;
            let x = if rtl { rect.right() - 5.0 } else { rect.left() + 2.0 };
            let bar = Rect::from_min_max(egui::pos2(x, rect.top() + 6.0), egui::pos2(x + 3.0, rect.bottom() - 6.0));
            // The text accent, not the brand accent: it keeps 3:1 on the well in both themes
            // (the brand vermilion falls to about 2.5:1 on the dark well).
            ui.painter().rect_filled(bar, CornerRadius::same(2), p.accent_text);
        }
    }
}
