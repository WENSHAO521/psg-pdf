//! Bake the contributor credits into the binary as static Rust tables, and embed the craft-i18n
//! interface catalogs. Nothing is read at run time.
//!
//! - contributors/contributors.json: commit stats per GitHub username, with a mark for whose people.toml
//!   entry is verified.
//! - contributors/people.toml: the names people chose for themselves. A name is used only when the
//!   JSON says the entry was verified (`people_entry`).
//!
//! A missing or malformed file gives empty tables (or no names) and a warning.
//!
//! - `CRAFT_I18N_DIR`, a craft-i18n checkout (storytold/craft-i18n, at the SHA in
//!   `craft-i18n.rev`): `craft_i18n.rs` holds `CRAFT_I18N`, one (locale, shared catalog, PdfCraft
//!   catalog) entry per locale that has a `pdfcraft.tsv`. Unset, or not a checkout (a warning),
//!   it is empty and the interface is English only; with `CRAFT_I18N_REQUIRED=1` (CI and releases)
//!   that is an error instead. Recipe: craft-i18n's `docs/integration.md`.
//!   The catalogs are written for PdfCraft, so each is embedded from a copy in `OUT_DIR` with the
//!   app name replaced ([`rebrand`]): the English keys then match this app's own strings, and the
//!   translations name Pagewise (頁衡 in Traditional and 页衡 in Simplified Chinese).

use std::fmt::Write as _;

use serde_json::Value;

fn main() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contributors");
    let json = read(&dir.join("contributors.json"), "the About window shows no contributors", |t| {
        serde_json::from_str::<Value>(t).map_err(|e| e.to_string())
    })
    .unwrap_or(Value::Null);
    let people = read(&dir.join("people.toml"), "contributors are shown by username only", |t| t.parse::<toml::Table>().map_err(|e| e.to_string()))
        .unwrap_or_default();
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default()).join("credits.rs");
    if let Err(e) = std::fs::write(&out, generate(&json, &people)) {
        println!("cargo::warning=writing {}: {e}", out.display());
    }
    let out = out.with_file_name("craft_i18n.rs");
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
        match copy(&app).and_then(|app| with_psg_rows(&app, &code)) {
            Ok(app) => embedded.push((code, shared, app)),
            Err(e) => println!("cargo::warning={e}; {code} is left out"),
        }
    }
    let mut o = String::from("/// (locale, shared catalog, Pagewise's catalog), one entry per locale; `\"\"` for a missing file.\n");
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
const APP_NAME: &str = "Pagewise";

/// The app's name in the translations of `locale`: its Chinese name in Chinese
/// (`psg_brand::Product::name_hant` / `name_hans`), the Latin one everywhere else.
fn local_name(locale: &str) -> &'static str {
    match locale {
        "zh-hant" | "zh-Hant" | "zh-TW" | "zh-HK" => "頁衡",
        "zh-hans" | "zh-Hans" | "zh-CN" | "zh" => "页衡",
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
                out.push_str(&context.replace(UPSTREAM_NAME, APP_NAME));
                out.push('\t');
                out.push_str(&source.replace(UPSTREAM_NAME, APP_NAME));
                out.push('\t');
                out.push_str(&replace_name(translation, local));
            }
            _ => out.push_str(&line.replace(UPSTREAM_NAME, APP_NAME)),
        }
    }
    out
}

/// `translation` with every [`UPSTREAM_NAME`] replaced by `local`. A Chinese name takes no spaces
/// from its Chinese neighbours ("關於 PdfCraft" becomes "關於頁衡", not "關於 頁衡"), while a space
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

/// PSG's own interface strings, which craft-i18n doesn't carry or carries untranslated:
/// `i18n/psg/<locale>.tsv` at the repository root, in the same TSV format. They are appended to
/// the (rebranded) app catalog, so they need the craft-i18n catalogs too; without them the
/// interface is English, as before. A PSG row replaces craft-i18n's row of the same context and
/// English, which is dropped first: a catalog keeps the first of two rows with one key, so
/// appended alone it would be skipped.
fn with_psg_rows(app: &std::path::Path, code: &str) -> Result<std::path::PathBuf, String> {
    let root = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default());
    let rows = root.join("../../i18n/psg").join(format!("{code}.tsv"));
    println!("cargo::rerun-if-changed={}", rows.display());
    let Ok(extra) = std::fs::read_to_string(&rows) else { return Ok(app.to_path_buf()) };
    // The (context, English) of a row: its first two columns, as written.
    let key = |line: &str| -> Option<(String, String)> {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.is_empty() || line.starts_with('#') {
            return None;
        }
        let mut columns = line.split('\t');
        let (Some(context), Some(english), Some(_)) = (columns.next(), columns.next(), columns.next()) else { return None };
        Some((context.to_owned(), english.to_owned()))
    };
    let replaced: std::collections::HashSet<(String, String)> = extra.lines().filter_map(key).collect();
    let craft = std::fs::read_to_string(app).map_err(|e| format!("{}: {e}", app.display()))?;
    let mut text: String = craft.lines().filter(|line| key(line).is_none_or(|k| !replaced.contains(&k))).flat_map(|line| [line, "\n"]).collect();
    text.push_str(&extra);
    std::fs::write(app, text).map_err(|e| format!("{}: {e}", app.display()))?;
    Ok(app.to_path_buf())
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

fn read<T>(path: &std::path::Path, fallback: &str, parse: impl Fn(&str) -> Result<T, String>) -> Option<T> {
    println!("cargo::rerun-if-changed={}", path.display());
    let r = std::fs::read_to_string(path).map_err(|e| e.to_string()).and_then(|t| parse(&t));
    if let Err(e) = &r {
        println!("cargo::warning={}: {e}; {fallback}", path.display());
    }
    r.ok()
}

/// A non-empty string field of someone's people.toml entry, as a Rust `Option<&str>` literal.
fn name(v: Option<&str>) -> String {
    match v.map(str::trim).filter(|s| !s.is_empty()) {
        Some(x) => format!("Some({x:?})"),
        None => "None".into(),
    }
}

fn s(v: &Value, k: &str) -> String {
    format!("{:?}", v.get(k).and_then(Value::as_str).unwrap_or(""))
}

fn n(v: &Value, k: &str) -> u64 {
    v.get(k).and_then(Value::as_u64).unwrap_or(0)
}

fn rows(json: &Value, k: &str) -> Vec<Value> {
    json.get(k).and_then(Value::as_array).cloned().unwrap_or_default()
}

fn generate(json: &Value, people: &toml::Table) -> String {
    let mut o = String::new();
    let _ = writeln!(o, "pub static TOTAL_COMMITS: u64 = {};", n(json, "commits"));
    let _ = writeln!(o, "pub static CONTRIBUTORS: &[Contributor] = &[");
    for c in rows(json, "contributors") {
        let login = c.get("login").and_then(Value::as_str).unwrap_or("");
        if login.is_empty() {
            continue;
        }
        // Names only from a verified, self-chosen people.toml entry.
        let entry = people.get("people").and_then(|p| p.get(login)).filter(|_| c.get("people_entry").and_then(Value::as_bool) == Some(true));
        let field = |k: &str| entry.and_then(|e| e.get(k)).and_then(toml::Value::as_str);
        let synced = entry.and_then(|e| e.get("sync_github_name")).and_then(toml::Value::as_bool) == Some(true);
        let display = field("display_name")
            .filter(|s| !s.trim().is_empty())
            .or_else(|| if synced { c.get("github_name").and_then(Value::as_str) } else { None });
        let _ = writeln!(
            o,
            "    Contributor {{ login: {login:?}, display_name: {}, real_name: {}, prs: {}, commits: {}, lines_added: {}, lines_deleted: {}, binary_added: {}, binary_deleted: {}, first_commit: {}, last_commit: {} }},",
            name(display),
            name(field("real_name")),
            n(&c, "prs"),
            n(&c, "commits"),
            n(&c, "lines_added"),
            n(&c, "lines_deleted"),
            n(&c, "binary_added"),
            n(&c, "binary_deleted"),
            s(&c, "first_commit"),
            s(&c, "last_commit"),
        );
    }
    let _ = writeln!(o, "];");
    let _ = writeln!(o, "pub static MODELS: &[Model] = &[");
    for m in rows(json, "models") {
        let _ = writeln!(
            o,
            "    Model {{ company: {}, model: {}, version: {}, commits: {}, lines_added: {}, lines_deleted: {} }},",
            s(&m, "company"),
            s(&m, "model"),
            s(&m, "version"),
            n(&m, "commits"),
            n(&m, "lines_added"),
            n(&m, "lines_deleted"),
        );
    }
    let _ = writeln!(o, "];");
    o
}
