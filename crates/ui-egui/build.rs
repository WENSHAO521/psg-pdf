//! Embed the craft-i18n interface catalogs. Nothing is read at run time.
//!
//! - `CRAFT_I18N_DIR`, a craft-i18n checkout (WENSHAO521/craft-i18n, Panopage's fork, at the SHA in
//!   `craft-i18n.rev`): `craft_i18n.rs` holds `CRAFT_I18N`, one (locale, shared catalog, PdfCraft
//!   catalog) entry per locale that has a `pdfcraft.tsv`. Unset, or not a checkout (a warning),
//!   it is empty and the interface is English only; with `CRAFT_I18N_REQUIRED=1` (CI and releases)
//!   that is an error instead. Recipe: craft-i18n's `docs/integration.md`.
//!   The catalogs are written for PdfCraft, so each is embedded from a copy in `OUT_DIR` with the
//!   app name replaced ([`rebrand`]): the English keys then match this app's own strings, and the
//!   translations name Panopage (全景頁 in Traditional and 全景页 in Simplified Chinese).

use std::fmt::Write as _;

fn main() {
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default()).join("craft_i18n.rs");
    if let Err(e) = std::fs::write(&out, craft_i18n()) {
        println!("cargo::error=writing {}: {e}", out.display());
    }
}

/// The catalog this app reads in each locale: `locales/<locale>/pdfcraft.tsv`.
const APP_CATALOG: &str = "pdfcraft.tsv";

/// `CRAFT_I18N` from `CRAFT_I18N_DIR`: the `Embedded` list the craft-i18n crate reads.
fn craft_i18n() -> String {
    println!("cargo::rerun-if-env-changed=CRAFT_I18N_DIR");
    println!("cargo::rerun-if-env-changed=CRAFT_I18N_REQUIRED");
    let required = std::env::var("CRAFT_I18N_REQUIRED").is_ok_and(|v| v.trim() == "1");
    let entries = match std::env::var_os("CRAFT_I18N_DIR").filter(|d| !d.is_empty()) {
        // Not canonicalized: on Windows that gives `\\?\C:\…`, which `include_str!` can't read.
        Some(dir) => match locales(&std::path::PathBuf::from(dir).join("locales")) {
            Ok(entries) => entries,
            Err(e) => {
                let level = if required { "error" } else { "warning" };
                println!("cargo::{level}=CRAFT_I18N_DIR: {e}; the interface is English only");
                Vec::new()
            }
        },
        None => {
            if required {
                println!("cargo::error=CRAFT_I18N_REQUIRED=1 but CRAFT_I18N_DIR is unset: a release must embed the translations");
            }
            Vec::new()
        }
    };
    let out_dir = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default()).join("craft-i18n");
    let mut embedded = Vec::new();
    for (code, shared, app) in entries {
        let copy = |path: &std::path::Path| rebrand(path, &out_dir.join(&code), &code);
        let shared = match shared.as_deref().map(copy) {
            Some(Ok(p)) => Some(p),
            Some(Err(e)) => {
                println!("cargo::warning={e}; {code} is left out");
                continue;
            }
            None => None,
        };
        match copy(&app) {
            Ok(app) => embedded.push((code, shared, app)),
            Err(e) => println!("cargo::warning={e}; {code} is left out"),
        }
    }
    let mut o = String::from("/// (locale, shared catalog, Panopage's catalog), one entry per locale; `\"\"` for a missing file.\n");
    o.push_str("pub static CRAFT_I18N: &craft_i18n::Embedded = &[\n");
    for (code, shared, app) in embedded {
        // `{:?}` escapes the path (Windows backslashes) as a Rust string literal.
        let shared = shared.map_or_else(|| "\"\"".to_string(), |p| format!("include_str!({p:?})"));
        let _ = writeln!(o, "    ({code:?}, {shared}, include_str!({app:?})),");
    }
    o.push_str("];\n");
    o
}

/// The name the craft-i18n catalogs use for this app, and the name it carries here
/// (`psg_brand::Product::Pdf.name()`; build scripts can't use the crate, so it is repeated).
const UPSTREAM_NAME: &str = "PdfCraft";
const APP_NAME: &str = "Panopage";
/// Names this app carried before, which rows written for it may still use ("Pagewise", its name
/// from 0.21.0): they read as [`APP_NAME`]. A translation that wrote the Latin
/// former name meant the Latin name (the Chinese lockup "Pagewise 頁衡"), so it gets the Latin
/// [`APP_NAME`] too, not the Chinese one.
const FORMER_NAMES: &[&str] = &["Pagewise"];

/// The Chinese names the app carried before (頁衡 / 页衡, with Pagewise), and the ones that
/// replace them (`psg_brand::Product::name_hant` / `name_hans`). Rows that wrote the old one read
/// as the new.
const FORMER_CHINESE_NAMES: &[(&str, &str)] = &[("頁衡", "全景頁"), ("页衡", "全景页")];

/// `text` with every former name of the app written as [`APP_NAME`], and every former Chinese
/// name as today's.
fn current_names(text: &str) -> std::borrow::Cow<'_, str> {
    let mut text = std::borrow::Cow::Borrowed(text);
    for former in FORMER_NAMES {
        if text.contains(former) {
            text = std::borrow::Cow::Owned(text.replace(former, APP_NAME));
        }
    }
    for (former, now) in FORMER_CHINESE_NAMES {
        if text.contains(former) {
            text = std::borrow::Cow::Owned(text.replace(former, now));
        }
    }
    text
}

/// The app's name in the translations of `locale`: its Chinese name in Chinese
/// (`psg_brand::Product::name_hant` / `name_hans`), the Latin one everywhere else.
fn local_name(locale: &str) -> &'static str {
    match locale {
        "zh-hant" | "zh-Hant" | "zh-TW" | "zh-HK" => "全景頁",
        "zh-hans" | "zh-Hans" | "zh-CN" | "zh" => "全景页",
        _ => APP_NAME,
    }
}

/// `text`, a catalog (`context <TAB> English source <TAB> translation` rows and `#` comments),
/// with every [`UPSTREAM_NAME`] replaced: by [`APP_NAME`] in the contexts and English keys, so they
/// match this app's own strings, and by [`local_name`] in the translations.
fn rebrand_text(text: &str, locale: &str) -> String {
    let local = local_name(locale);
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let fields: Vec<&str> = line.splitn(3, '\t').collect();
        match fields.as_slice() {
            [context, source, translation] if !line.starts_with('#') => {
                out.push_str(&current_names(context).replace(UPSTREAM_NAME, APP_NAME));
                out.push('\t');
                out.push_str(&current_names(source).replace(UPSTREAM_NAME, APP_NAME));
                out.push('\t');
                out.push_str(&replace_name(&current_names(translation), local));
            }
            _ => out.push_str(&line.replace(UPSTREAM_NAME, APP_NAME)),
        }
    }
    out
}

/// `translation` with every [`UPSTREAM_NAME`] replaced by `local`. A Chinese name takes no spaces
/// from its Chinese neighbours ("關於 PdfCraft" becomes "關於全景頁", not "關於 全景頁"), while a space
/// beside Latin text, digits or a placeholder stays.
fn replace_name(translation: &str, local: &str) -> String {
    let cjk_name = !local.is_ascii();
    let mut out = String::with_capacity(translation.len());
    let mut rest = translation;
    while let Some(at) = rest.find(UPSTREAM_NAME) {
        let mut before = &rest[..at];
        let mut after = &rest[at + UPSTREAM_NAME.len()..];
        if cjk_name {
            if let Some(b) = before.strip_suffix(' ')
                && b.chars().next_back().is_some_and(|c| !c.is_ascii())
            {
                before = b;
            }
            if let Some(a) = after.strip_prefix(' ')
                && a.chars().next().is_some_and(|c| !c.is_ascii())
            {
                after = a;
            }
        }
        out.push_str(before);
        out.push_str(local);
        rest = after;
    }
    out.push_str(rest);
    out
}

/// Copy the catalog at `path` (of `locale`) into `dir` rebranded ([`rebrand_text`]), and return
/// the copy's path.
fn rebrand(path: &std::path::Path, dir: &std::path::Path, locale: &str) -> Result<std::path::PathBuf, String> {
    let name = path.file_name().ok_or_else(|| format!("{} has no file name", path.display()))?;
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let out = dir.join(name);
    std::fs::write(&out, rebrand_text(&text, locale)).map_err(|e| format!("{}: {e}", out.display()))?;
    Ok(out)
}

/// One embedded locale: its code, its `common.tsv` if it has one, and its PdfCraft catalog.
type Locale = (String, Option<std::path::PathBuf>, std::path::PathBuf);

/// Every locale under `dir` with PdfCraft's catalog, by code. An error when `dir` isn't a
/// craft-i18n `locales/` directory.
fn locales(dir: &std::path::Path) -> Result<Vec<Locale>, String> {
    // Build scripts run in the crate's directory and `include_str!` resolves against the
    // generated file, so a relative path would mean two different places.
    if !dir.is_absolute() {
        return Err(format!("{} is not an absolute path", dir.display()));
    }
    // Before read_dir, so a checkout that appears later reruns the script.
    println!("cargo::rerun-if-changed={}", dir.display());
    let list = std::fs::read_dir(dir).map_err(|e| format!("{} is not a craft-i18n checkout ({e})", dir.display()))?;
    let mut out = Vec::new();
    for entry in list.flatten() {
        let path = entry.path();
        let Some(code) = path.file_name().and_then(|n| n.to_str()).map(str::to_string) else { continue };
        let app = path.join(APP_CATALOG);
        if !app.is_file() {
            continue;
        }
        println!("cargo::rerun-if-changed={}", app.display());
        let shared = Some(path.join("common.tsv")).filter(|p| p.is_file());
        if let Some(p) = &shared {
            println!("cargo::rerun-if-changed={}", p.display());
        }
        out.push((code, shared, app));
    }
    if out.is_empty() {
        return Err(format!("{} has no locale with a {APP_CATALOG}", dir.display()));
    }
    out.sort();
    Ok(out)
}
