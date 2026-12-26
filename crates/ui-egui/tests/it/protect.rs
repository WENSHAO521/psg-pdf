//! Protect Using Password in the real shell (egui_kittest).

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pdfcraft_ui_egui::{Dialog, PdfCraftApp};

const FIXTURE: &[u8] = b"%PDF-1.7
1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj
2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj
3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] >> endobj
trailer << /Root 1 0 R >>
%%EOF";

fn harness() -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(|_cc| {
        let mut app = PdfCraftApp::new();
        app.set_option("language", "en").unwrap();
        app.open_bytes("doc.pdf", None, FIXTURE.to_vec()).unwrap();
        app
    });
    h.run_steps(4);
    h
}

fn type_into(h: &mut Harness<'static, PdfCraftApp>, label: &str, text: &str) {
    h.get_by_label(label).click();
    h.run_steps(2);
    h.get_by_label(label).type_text(text);
    h.run_steps(2);
}

#[test]
fn protecting_for_viewing_requires_matching_passwords_and_saves_encrypted() {
    let mut h = harness();
    assert!(h.state_mut().execute("protect.password"));
    h.run_steps(2);
    assert_eq!(h.state().dialog, Some(Dialog::Protect));
    h.get_by_label("Viewing");
    type_into(&mut h, "Type Password", "Open-Sesame-42");
    type_into(&mut h, "Re-type Password", "Open-Sesame-4");
    h.get_by_label_contains("don't match");
    assert!(h.query_by(|n| n.label().as_deref() == Some("Apply") && n.is_disabled()).is_some(), "Apply is disabled");
    type_into(&mut h, "Re-type Password", "2");
    h.get_by_label("Strength: Strong");
    h.get_by_label("Apply").click();
    h.run_steps(3);
    assert_eq!(h.state().dialog, None);
    let id = h.state().views[0].id;
    let doc = h.state().session.get(id).unwrap();
    assert!(doc.info.encrypted && doc.dirty);
    assert!(doc.security_summary().unwrap().pending);
    // What Save writes needs the password.
    let bytes = h.state().session.save_bytes(id).unwrap();
    let mut s = pdfcraft_engine::Session::new();
    assert!(s.open("p.pdf", None, bytes.clone(), None).is_err());
    assert!(s.open("p.pdf", None, bytes, Some("Open-Sesame-42")).is_ok());
    // Remove security is now offered, and undo also takes the protection back.
    assert!(h.state_mut().execute("protect.remove"));
    h.state_mut().undo();
    h.state_mut().undo();
    assert!(!h.state().session.get(id).unwrap().info.encrypted);
}

#[test]
fn editing_restrictions_via_advanced_options() {
    let mut h = harness();
    h.state_mut().execute("protect.password");
    h.run_steps(2);
    h.get_by_label("Editing").click();
    h.run_steps(2);
    h.get_by_label("Advanced Options ⌄").click();
    h.run_steps(2);
    h.get_by_label("Enable copying of text, images, and other content").click();
    h.run_steps(1);
    type_into(&mut h, "Type Password", "boss");
    type_into(&mut h, "Re-type Password", "boss");
    h.get_by_label("Apply").click();
    h.run_steps(3);
    let id = h.state().views[0].id;
    let sec = h.state().session.get(id).unwrap().security_summary().unwrap();
    assert!(sec.permissions.copy() && sec.permissions.print() && !sec.permissions.modify() && !sec.permissions.annotate());
    // Remove security is disabled for nobody here: this session set it.
    assert!(h.state().session.get(id).unwrap().allows_security_change());
}

/// Protect ▸ Encrypt with certificate: recipients come from certificate files (one without an RSA
/// key is turned away with a notice), and the copy saved is encrypted for them while the open
/// document stays as it is.
#[test]
fn encrypting_a_copy_for_a_certificate_from_its_dialog() {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../sign/tests/data/");
    let mut h = harness();
    assert!(h.state_mut().execute("protect.certificate"));
    h.run_steps(2);
    assert_eq!(h.state().dialog, Some(Dialog::CertificateEncrypt));
    h.get_by_label("No recipients yet.");
    assert!(h.query_by(|n| n.label().as_deref() == Some("Save encrypted copy…") && n.is_disabled()).is_some(), "nothing to save for yet");
    let ec = pdfcraft_engine::sign::pkcs12::open(&std::fs::read(format!("{data}ec-p256.p12")).unwrap(), "test").unwrap();
    h.state_mut().use_files(pdfcraft_ui_egui::FilePurpose::RecipientCertificates, vec![("ec.cer".into(), ec.certificate.raw.clone())]);
    h.run_steps(2);
    assert!(h.state().toast.as_ref().is_some_and(|t| t.0.contains("has no RSA key")), "{:?}", h.state().toast);
    h.get_by_label("No recipients yet.");
    let pem = std::fs::read(format!("{data}rsa.crt.pem")).unwrap();
    h.state_mut().use_files(pdfcraft_ui_egui::FilePurpose::RecipientCertificates, vec![("rsa.pem".into(), pem.clone()), ("again.pem".into(), pem)]);
    h.run_steps(2);
    h.get_by_label("Test Signer RSA");
    assert_eq!(h.query_all_by_label("Remove").count(), 1, "the same certificate is listed once");
    let out = std::env::temp_dir().join(format!("panopage-cert-{}.pdf", std::process::id()));
    h.state_mut().save_override = Some(out.to_string_lossy().into_owned());
    h.get_by_label("Save encrypted copy…").click();
    h.run_steps(3);
    assert_eq!(h.state().dialog, None, "the dialog closes once saved: {:?}", h.state().toast);
    let bytes = std::fs::read(&out).unwrap();
    assert!(String::from_utf8_lossy(&bytes).contains("/Adobe.PubSec"));
    let id = h.state().views[0].id;
    assert!(!h.state().session.get(id).unwrap().info.encrypted, "the open document stays as it is");
    let _ = std::fs::remove_file(out);
}

/// The certificate dialog keeps still once open: its button row once took all the height it was
/// offered, so the dialog grew every frame and a click landed below the check box it aimed at.
#[test]
fn the_certificate_dialog_keeps_still_and_its_check_boxes_take_a_click() {
    use egui_kittest::kittest::NodeT as _;
    let mut h = harness();
    assert!(h.state_mut().execute("protect.certificate"));
    h.run_steps(3);
    let top = |h: &Harness<'static, PdfCraftApp>| {
        h.get_by_label("Enable copying of text, images, and other content").accesskit_node().bounding_box().map_or(f64::NAN, |r| r.y0)
    };
    let first = top(&h);
    h.run_steps(10);
    // A point of settling as the layout rounds is fine; growing every frame is not.
    assert!((top(&h) - first).abs() <= 2.0, "the dialog moved while open: {first} then {}", top(&h));
    h.get_by_label("Enable copying of text, images, and other content").click();
    h.run_steps(3);
    let copy = h.get_by_label("Enable copying of text, images, and other content");
    assert_eq!(copy.accesskit_node().toggled(), Some(egui::accesskit::Toggled::False));
}
