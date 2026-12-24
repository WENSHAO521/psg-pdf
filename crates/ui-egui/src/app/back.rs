//! The way back from a document, a phone's Back button above all (docs/android.md): it closes what
//! is on top, one thing at a time, and leaves the app only from Home.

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
        if self.phone && self.active.is_some() && self.close_phone_panel() {
            return true;
        }
        self.go_home()
    }

    /// Shows Home, whatever was open over the document. False when it is showing already.
    pub(crate) fn go_home(&mut self) -> bool {
        let left = self.active.take().is_some() || self.combine_tab.focused || self.all_tools_full;
        self.combine_tab.focused = false;
        self.all_tools_full = false;
        left
    }

    /// On a phone, Back closes the panel over the page, then puts the tools away, before it leaves the document.
    fn close_phone_panel(&mut self) -> bool {
        use crate::{LeftPanel, Mode, QuickTool};
        if self.right.take().is_some() {
            return true;
        }
        if self.mode != Mode::Read {
            let list = self.left != LeftPanel::AllTools && self.left_open;
            self.left = LeftPanel::AllTools;
            if !list {
                self.switch_mode(Mode::Read, true);
            }
            return true;
        }
        let row = std::mem::take(&mut self.phone_row);
        self.quick_tool = QuickTool::Select;
        row != crate::chrome::phone::Row::None
    }

    /// Offers the document as it is now, saved or not, to other apps.
    pub(crate) fn share_document(&mut self) {
        let (Some((_, id)), Some(share)) = (self.active_ids(), self.share.clone()) else { return };
        if !self.commit_typing_in(id) {
            return;
        }
        let Some(name) = self.session.get(id).map(|doc| doc.name.clone()) else { return };
        let shared = self.session.save_bytes(id).map_err(|e| e.to_string()).and_then(|bytes| share(&name, &bytes));
        if let Err(e) = shared {
            self.notify(e);
        }
    }
}
