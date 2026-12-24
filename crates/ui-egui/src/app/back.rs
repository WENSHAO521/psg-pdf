//! Android's Back button (docs/android.md): it closes what is on top, one thing at a time, and
//! leaves the app only from Home.

use crate::PdfCraftApp;

impl PdfCraftApp {
    /// Whether Escape has something to close now: a dialog, a menu, a full-screen page, or a
    /// text field's focus. Back then stands for Escape.
    pub fn escape_closes_something(&self, ctx: &egui::Context) -> bool {
        self.over_pages(ctx) || self.full_screen || ctx.egui_wants_keyboard_input()
    }

    /// Goes from a document (or the full list of tools) to Home, leaving its tab open. False when
    /// Home is showing already.
    pub fn leave_document(&mut self) -> bool {
        let left = self.active.take().is_some() || self.combine_tab.focused || self.all_tools_full;
        self.combine_tab.focused = false;
        self.all_tools_full = false;
        left
    }
}
