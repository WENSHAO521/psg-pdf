//! Notices (UI-12): an error is marked and stays until it is read or closed, and an internal error
//! says what stopped in plain words, keeping the program's own message for the details it offers
//! to copy.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pdfcraft_ui_egui::{NoticeKind, PdfCraftApp};

fn harness() -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_eframe(|_cc| {
        let mut app = PdfCraftApp::new();
        app.set_option("language", "en").unwrap();
        app
    });
    h.run_steps(3);
    h
}

fn toast(h: &Harness<'static, PdfCraftApp>) -> Option<String> {
    h.state().toast.as_ref().map(|t| t.0.clone())
}

#[test]
fn an_internal_error_names_the_action_and_copies_its_details() {
    let mut h = harness();
    h.state_mut().notify_internal("pages.rotate", Some("Rotate pages"), "index out of bounds: the len is 3 but the index is 5", false);
    h.run_steps(2);
    let shown = toast(&h).unwrap_or_default();
    assert_eq!(shown, "“Rotate pages” didn't finish because of an internal problem. Your documents are unchanged.");
    assert!(!shown.contains("index out of bounds"), "the program's own message stays out of the notice");
    h.get_by_label("Copy details").click();
    h.run_steps(1);
    let copied: Vec<String> = h
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|c| if let egui::OutputCommand::CopyText(t) = c { Some(t.clone()) } else { None })
        .collect();
    assert_eq!(copied.len(), 1, "{copied:?}");
    assert!(
        copied[0].contains("Module: pages.rotate") && copied[0].contains("Error code: PNP-INT-") && copied[0].contains("the len is 3"),
        "{}",
        copied[0]
    );
    h.run_steps(1);
    assert_eq!(toast(&h).as_deref(), Some("Copied to the clipboard"));
    assert_eq!(h.state().toast_kind, NoticeKind::Info);
}

#[test]
fn an_error_stays_past_a_notice_s_time_and_closes_when_asked() {
    let mut h = harness();
    let closes = h.query_all_by_label("Close").count();
    h.state_mut().notify_error("the file is damaged and can't be read");
    h.run_steps(2);
    assert_eq!(h.query_all_by_label("Close").count(), closes + 1, "the error has its own Close button");
    assert_eq!(h.state().toast_kind, NoticeKind::Error);
    // Five seconds later, past the 3.5 seconds a piece of news stays, the error is still there.
    let now = h.ctx.input(|i| i.time);
    if let Some((_, start)) = h.state_mut().toast.as_mut() {
        *start = now - 5.0;
    }
    h.run_steps(2);
    assert_eq!(toast(&h).as_deref(), Some("the file is damaged and can't be read"));
    // The notice's Close is the one beside its text.
    let text = h.query_all_by_value("the file is damaged and can't be read").next().expect("the notice's text").rect().center();
    h.query_all_by_label("Close")
        .min_by(|a, b| a.rect().center().distance(text).total_cmp(&b.rect().center().distance(text)))
        .expect("the notice's Close")
        .click();
    h.run_steps(2);
    assert_eq!(toast(&h), None);
}

#[test]
fn news_has_no_close_button_and_goes_on_its_own() {
    let mut h = harness();
    let closes = h.query_all_by_label("Close").count();
    h.state_mut().notify("Saved");
    h.run_steps(2);
    assert_eq!(h.state().toast_kind, NoticeKind::Info);
    assert_eq!(h.query_all_by_label("Close").count(), closes);
    assert!(h.query_by_label("Copy details").is_none());
    let now = h.ctx.input(|i| i.time);
    if let Some((_, start)) = h.state_mut().toast.as_mut() {
        *start = now - 5.0;
    }
    h.run_steps(2);
    assert_eq!(toast(&h), None, "news is gone after 3.5 seconds");
}

#[test]
fn a_form_scripts_message_after_an_internal_error_is_not_dressed_as_it() {
    let mut h = harness();
    h.state_mut().notify_internal("pages.rotate", Some("Rotate pages"), "boom", false);
    h.state_mut().show_script_messages(vec![pdfcraft_engine::js::Message::plain("Please fill in the date")]);
    h.run_steps(2);
    // The error's time runs out and the waiting script message takes the toast.
    let now = h.ctx.input(|i| i.time);
    if let Some((_, start)) = h.state_mut().toast.as_mut() {
        *start = now - 20.0;
    }
    h.run_steps(3);
    assert_eq!(toast(&h).as_deref(), Some("Please fill in the date"));
    assert_eq!(h.state().toast_kind, NoticeKind::Info, "no warning mark or error's time");
    assert_eq!(h.state().toast_details, None, "no details of the earlier failure to copy");
}

#[test]
fn a_command_that_did_not_work_is_named_in_its_notice() {
    let mut h = harness();
    h.state_mut().notify_command_failed("print.dialog", "the printer is offline");
    h.run_steps(1);
    assert_eq!(toast(&h).as_deref(), Some("“Print” didn't work: the printer is offline"));
    assert_eq!(h.state().toast_kind, NoticeKind::Error);
}

#[test]
fn a_failed_command_is_named_in_the_interface_language() {
    if crate::support::skip_without_catalogs("a_failed_command_is_named_in_the_interface_language") {
        return;
    }
    let mut h = harness();
    h.state_mut().set_option("language", "zh-hant").unwrap();
    h.run_steps(1);
    h.state_mut().notify_command_failed("file.revert", "x");
    h.run_steps(1);
    let shown = toast(&h).unwrap_or_default();
    assert!(shown.ends_with("沒有完成：x") && !shown.contains("Revert"), "{shown}");
}

/// A timestamp that can't start, pressed in its dialog, names the command as well as the reason.
#[test]
fn a_timestamp_that_cannot_start_says_which_command_did_not_work() {
    let mut h = harness();
    h.state_mut().open_bytes("a.pdf", None, crate::support::fixtures::pdf_pages(1)).unwrap();
    crate::support::settle(&mut h);
    h.state_mut().timestamp_server = "tsa.example.com".into();
    assert!(h.state_mut().execute("sign.timestamp"));
    h.run_steps(2);
    h.get_by_label("Add timestamp…").click();
    h.run_steps(2);
    assert_eq!(toast(&h).as_deref(), Some("“Add a document timestamp” didn't work: a timestamp server's address starts with https:// or http://"));
    assert_eq!(h.state().toast_kind, NoticeKind::Error);
}
