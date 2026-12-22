//! Spreadsheet (.xlsx, Office Open XML SpreadsheetML): one worksheet per page. A table the
//! page lays out becomes a grid of cells (a header cell that stretches over sub-columns is
//! merged across them); the other paragraphs each take a row in the first column, in reading
//! order. Cells that read as numbers ("1,234.50", "-7", "12%") are stored as numbers so they
//! can be summed; anything else, a number with leading zeros or more digits than a spreadsheet
//! keeps included, stays text. Bold text stays bold. Pictures are left out.

use crate::layout::{Item, Page, Run, body_size, page_items};
use crate::{Zip, esc};

/// The most rows a worksheet holds.
const MAX_ROWS: usize = 1_048_576;
/// The most columns a worksheet holds.
const MAX_COLUMNS: usize = 16_384;
/// The most characters one cell holds.
const MAX_CELL_CHARS: usize = 32_767;
/// Significant digits a spreadsheet keeps in a number; longer digit strings stay text.
const MAX_DIGITS: usize = 15;
/// Widest column, in characters.
const MAX_WIDTH: usize = 80;

/// What a cell holds.
#[derive(Clone, Debug, PartialEq)]
enum Value {
    Text(String),
    Number(f64),
    /// A percentage, stored as its fraction (12% is 0.12).
    Percent(f64),
}

#[derive(Clone, Debug, PartialEq)]
struct XCell {
    value: Value,
    bold: bool,
    /// Grid columns the cell covers (1 for a plain cell).
    span: usize,
}

/// A worksheet: rows of cells (`None` is an empty cell), and whether some of the page's text
/// was past what a worksheet holds.
#[derive(Default)]
struct Sheet {
    rows: Vec<Vec<Option<XCell>>>,
    truncated: bool,
}

impl Sheet {
    fn push(&mut self, row: Vec<Option<XCell>>) {
        if self.rows.len() < MAX_ROWS {
            self.rows.push(row);
        } else if row.iter().any(Option::is_some) {
            self.truncated = true;
        }
    }

    /// `text` cut to what one cell holds; a cut is recorded.
    fn cell_text(&mut self, text: &str) -> String {
        let mut chars = text.chars();
        let kept: String = chars.by_ref().take(MAX_CELL_CHARS).collect();
        self.truncated |= chars.next().is_some();
        kept
    }

    fn gap(&mut self) {
        if self.rows.last().is_some_and(|r| !r.is_empty()) {
            self.push(Vec::new());
        }
    }
}

/// A cell's value from its text: a number when the whole text reads as one.
fn value(text: &str) -> Value {
    let t = text.trim();
    let (body, percent) = match t.strip_suffix('%') {
        Some(b) => (b.trim_end(), true),
        None => (t, false),
    };
    match number(body) {
        Some(n) if percent => Value::Percent(n / 100.0),
        Some(n) => Value::Number(n),
        None => Value::Text(t.to_string()),
    }
}

/// Text as a SpreadsheetML string: a literal `_xHHHH_` would be read as an escaped character,
/// so its underscore is itself escaped (`_x005F_`). XML escaping comes after.
fn sml_text(t: &str) -> String {
    let b = t.as_bytes();
    let mut out = String::with_capacity(t.len());
    for (i, c) in t.char_indices() {
        let escape = c == '_'
            && b.get(i + 1) == Some(&b'x')
            && b.get(i + 2..i + 6).is_some_and(|h| h.iter().all(u8::is_ascii_hexdigit))
            && b.get(i + 6) == Some(&b'_');
        if escape {
            out.push_str("_x005F_");
        } else {
            out.push(c);
        }
    }
    out
}

/// `s` as a number: an optional minus sign, digits (grouped in threes by commas or not), and
/// an optional decimal part. Leading zeros ("007", an id) and digit strings longer than a
/// spreadsheet keeps are not numbers.
fn number(s: &str) -> Option<f64> {
    let (neg, rest) = match s.strip_prefix('-').or_else(|| s.strip_prefix('\u{2212}')) {
        Some(r) => (true, r),
        None => (false, s),
    };
    let (int, frac) = match rest.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (rest, None),
    };
    if int.is_empty() || frac.is_some_and(|f| f.is_empty() || !f.bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    let digits: String = if int.contains(',') {
        let mut groups = int.split(',');
        let first = groups.next()?;
        if first.is_empty() || first.len() > 3 || !first.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let mut d = first.to_string();
        for g in groups {
            if g.len() != 3 || !g.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            d.push_str(g);
        }
        d
    } else if int.bytes().all(|b| b.is_ascii_digit()) {
        int.to_string()
    } else {
        return None;
    };
    if digits.len() > 1 && digits.starts_with('0') {
        return None;
    }
    let significant = digits.trim_start_matches('0').len() + frac.map_or(0, str::len);
    if significant > MAX_DIGITS {
        return None;
    }
    let text = match frac {
        Some(f) => format!("{digits}.{f}"),
        None => digits,
    };
    let n: f64 = text.parse().ok()?;
    n.is_finite().then_some(if neg { -n } else { n })
}

/// A paragraph's text, and whether all of it is bold.
fn paragraph_text(runs: &[Run]) -> (String, bool) {
    let text: String = runs.iter().map(|r| r.text.as_str()).collect();
    (text.trim().to_string(), !runs.is_empty() && runs.iter().all(|r| r.block.bold))
}

fn page_sheet(page: &Page, body: f64) -> Sheet {
    let mut sheet = Sheet::default();
    for item in page_items(page, body) {
        match item {
            Item::Para(runs, _) => {
                let (text, bold) = paragraph_text(&runs);
                if !text.is_empty() {
                    // A paragraph is text even when it reads as a number (a page number, a year
                    // on its own line): only a table's cells are figures.
                    let value = Value::Text(sheet.cell_text(&text));
                    sheet.push(vec![Some(XCell { value, bold, span: 1 })]);
                }
            }
            Item::Table(t) => {
                sheet.gap();
                for row in &t.rows {
                    let mut out: Vec<Option<XCell>> = Vec::new();
                    for c in row {
                        if out.len() >= MAX_COLUMNS {
                            sheet.truncated |= !c.text.trim().is_empty();
                            continue;
                        }
                        let span = c.span.clamp(1, MAX_COLUMNS - out.len());
                        let text = c.text.trim();
                        let cell = (!text.is_empty()).then(|| {
                            let value = match value(text) {
                                Value::Text(t) => Value::Text(sheet.cell_text(&t)),
                                v => v,
                            };
                            XCell { value, bold: c.bold, span }
                        });
                        out.push(cell);
                        // The columns a merged cell covers stay empty.
                        out.extend(std::iter::repeat_n(None, span - 1));
                    }
                    sheet.push(out);
                }
                sheet.gap();
            }
            Item::Img(_) | Item::PageBreak => {}
        }
    }
    while sheet.rows.last().is_some_and(Vec::is_empty) {
        sheet.rows.pop();
    }
    sheet
}

/// The column letters for 0-based column `c` (0 is A, 26 is AA).
fn column_name(c: usize) -> String {
    let mut n = c + 1;
    let mut out = Vec::new();
    while n > 0 {
        let r = (n - 1) % 26;
        out.push(b'A' + r as u8);
        n = (n - 1) / 26;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

fn format_number(n: f64) -> String {
    // Rust prints the shortest text that reads back as the same number, never an exponent
    // for values a cell from the page could hold.
    let s = format!("{n}");
    if s == "-0" { "0".into() } else { s }
}

fn sheet_xml(sheet: &Sheet) -> String {
    let columns = sheet.rows.iter().map(Vec::len).max().unwrap_or(0);
    // Each column as wide as its longest single-column text, so the figures can be read.
    let mut widths = vec![0usize; columns];
    for row in &sheet.rows {
        for (c, cell) in row.iter().enumerate() {
            let Some(cell) = cell.as_ref().filter(|x| x.span == 1) else { continue };
            let len = match &cell.value {
                Value::Text(t) => t.chars().count(),
                Value::Number(n) | Value::Percent(n) => format_number(*n).len() + 1,
            };
            if let Some(w) = widths.get_mut(c) {
                *w = (*w).max(len);
            }
        }
    }
    let mut x = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">",
    );
    if widths.iter().any(|w| *w > 0) {
        x.push_str("<cols>");
        for (c, w) in widths.iter().enumerate() {
            let w = (*w).clamp(8, MAX_WIDTH) as f64 + 2.0;
            x.push_str(&format!("<col min=\"{n}\" max=\"{n}\" width=\"{w}\" customWidth=\"1\"/>", n = c + 1));
        }
        x.push_str("</cols>");
    }
    x.push_str("<sheetData>");
    let mut merges = Vec::new();
    for (r, row) in sheet.rows.iter().enumerate() {
        let rn = r + 1;
        if row.iter().all(Option::is_none) {
            continue;
        }
        x.push_str(&format!("<row r=\"{rn}\">"));
        for (c, cell) in row.iter().enumerate() {
            let Some(cell) = cell else { continue };
            let at = format!("{}{rn}", column_name(c));
            if cell.span > 1 {
                merges.push(format!("{at}:{}{rn}", column_name(c + cell.span - 1)));
            }
            // Styles: 0 plain, 1 bold, 2 percent, 3 bold percent (styles.xml).
            let percent = matches!(cell.value, Value::Percent(_));
            let style = usize::from(cell.bold) + if percent { 2 } else { 0 };
            let s = if style > 0 { format!(" s=\"{style}\"") } else { String::new() };
            match &cell.value {
                Value::Text(t) => {
                    x.push_str(&format!("<c r=\"{at}\" t=\"inlineStr\"{s}><is><t xml:space=\"preserve\">{}</t></is></c>", esc(&sml_text(t))));
                }
                Value::Number(n) | Value::Percent(n) => x.push_str(&format!("<c r=\"{at}\"{s}><v>{}</v></c>", format_number(*n))),
            }
        }
        x.push_str("</row>");
    }
    x.push_str("</sheetData>");
    if !merges.is_empty() {
        x.push_str(&format!("<mergeCells count=\"{}\">", merges.len()));
        for m in &merges {
            x.push_str(&format!("<mergeCell ref=\"{m}\"/>"));
        }
        x.push_str("</mergeCells>");
    }
    x.push_str("</worksheet>");
    x
}

const STYLES: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">\
<fonts count=\"2\"><font><sz val=\"11\"/><name val=\"Calibri\"/><family val=\"2\"/></font><font><b/><sz val=\"11\"/><name val=\"Calibri\"/><family val=\"2\"/></font></fonts>\
<fills count=\"2\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill></fills>\
<borders count=\"1\"><border><left/><right/><top/><bottom/><diagonal/></border></borders>\
<cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs>\
<cellXfs count=\"4\">\
<xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/>\
<xf numFmtId=\"0\" fontId=\"1\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyFont=\"1\"/>\
<xf numFmtId=\"10\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyNumberFormat=\"1\"/>\
<xf numFmtId=\"10\" fontId=\"1\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyFont=\"1\" applyNumberFormat=\"1\"/>\
</cellXfs>\
<cellStyles count=\"1\"><cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/></cellStyles>\
</styleSheet>";

/// The document as a spreadsheet, one worksheet per page (named "Page 1", "Page 2", …).
pub fn xlsx(pages: &[Page], title: &str) -> Vec<u8> {
    xlsx_checked(pages, title).0
}

/// [`xlsx`], and the pages (0-based) whose text went past what a worksheet holds (a cell's
/// 32,767 characters, its rows or columns): that text is missing from the file.
pub fn xlsx_checked(pages: &[Page], title: &str) -> (Vec<u8>, Vec<usize>) {
    let body = body_size(pages);
    let mut sheets: Vec<Sheet> = pages.iter().map(|p| page_sheet(p, body)).collect();
    let truncated: Vec<usize> = sheets.iter().enumerate().filter(|(_, s)| s.truncated).map(|(i, _)| i).collect();
    // A workbook needs at least one worksheet.
    if sheets.is_empty() {
        sheets.push(Sheet::default());
    }
    let n = sheets.len();
    let mut zip = Zip::default();
    let mut types = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
<Default Extension=\"xml\" ContentType=\"application/xml\"/>\
<Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/>\
<Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/>\
<Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/>",
    );
    for i in 1..=n {
        types.push_str(&format!(
            "<Override PartName=\"/xl/worksheets/sheet{i}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>"
        ));
    }
    types.push_str("</Types>");
    zip.add("[Content_Types].xml", types.as_bytes(), true);
    zip.add(
        "_rels/.rels",
        b"<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/>\
<Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/>\
</Relationships>",
        true,
    );
    zip.add(
        "docProps/core.xml",
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>{}</dc:title></cp:coreProperties>",
            esc(title)
        )
        .as_bytes(),
        true,
    );
    let mut workbook = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets>",
    );
    let mut rels = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
    );
    for i in 1..=n {
        workbook.push_str(&format!("<sheet name=\"Page {i}\" sheetId=\"{i}\" r:id=\"rId{i}\"/>"));
        rels.push_str(&format!(
            "<Relationship Id=\"rId{i}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet{i}.xml\"/>"
        ));
    }
    workbook.push_str("</sheets></workbook>");
    rels.push_str(&format!(
        "<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/></Relationships>",
        n + 1
    ));
    zip.add("xl/workbook.xml", workbook.as_bytes(), true);
    zip.add("xl/_rels/workbook.xml.rels", rels.as_bytes(), true);
    zip.add("xl/styles.xml", STYLES.as_bytes(), true);
    for (i, sheet) in sheets.iter().enumerate() {
        zip.add(&format!("xl/worksheets/sheet{}.xml", i + 1), sheet_xml(sheet).as_bytes(), true);
    }
    (zip.finish(), truncated)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Block;

    fn block(text: &str, x: f64, y: f64, bold: bool) -> Block {
        Block {
            text: text.into(),
            rect: [x, y, x + 6.0 * text.len() as f64, y + 10.0],
            size: 10.0,
            bold,
            italic: false,
            color: [0.0; 3],
            rotation: 0.0,
            space_around: [false; 2],
        }
    }

    #[test]
    fn numbers_read_as_numbers_and_ids_stay_text() {
        assert_eq!(value("1,234.50"), Value::Number(1234.5));
        assert_eq!(value("-7"), Value::Number(-7.0));
        assert_eq!(value("\u{2212}3.5"), Value::Number(-3.5));
        assert_eq!(value("12%"), Value::Percent(0.12));
        assert_eq!(value("0.5"), Value::Number(0.5));
        assert_eq!(value("0"), Value::Number(0.0));
        for text in ["007", "1,23", "12,3456", "1.2.3", "$5", "1e5", "12345678901234567", "", "-", "."] {
            assert_eq!(value(text), Value::Text(text.into()), "{text:?}");
        }
        assert_eq!(column_name(0), "A");
        assert_eq!(column_name(25), "Z");
        assert_eq!(column_name(26), "AA");
        assert_eq!(column_name(16_383), "XFD");
    }

    #[test]
    fn a_table_becomes_a_grid_and_paragraphs_take_rows() {
        let mut blocks = vec![block("Quarterly figures", 50.0, 700.0, true)];
        for (r, row) in [["Region", "Sales"], ["North", "1,200"], ["South", "980"], ["West", "15%"]].iter().enumerate() {
            let y = 650.0 - 20.0 * r as f64;
            blocks.push(block(row[0], 50.0, y, r == 0));
            blocks.push(block(row[1], 200.0, y, r == 0));
        }
        let page = Page { width: 612.0, height: 792.0, blocks, ..Page::default() };
        let sheet = page_sheet(&page, 10.0);
        let xml = sheet_xml(&sheet);
        assert!(xml.contains("<c r=\"A1\" t=\"inlineStr\" s=\"1\"><is><t xml:space=\"preserve\">Quarterly figures</t></is></c>"), "{xml}");
        assert!(xml.contains(">Region<") && xml.contains(">North<"), "{xml}");
        assert!(xml.contains("<v>1200</v>") && xml.contains("<v>980</v>"), "{xml}");
        assert!(xml.contains(" s=\"2\"><v>0.15</v>"), "{xml}");
        // The table starts a row after the title, in the next row's first two columns.
        let north = sheet.rows.iter().position(|r| r.first().and_then(|c| c.as_ref()).is_some_and(|c| c.value == Value::Text("North".into())));
        let row = north.and_then(|i| sheet.rows.get(i)).cloned().unwrap_or_default();
        assert_eq!(row.get(1).cloned().flatten().map(|c| c.value), Some(Value::Number(1200.0)));
    }

    #[test]
    fn the_workbook_has_a_sheet_per_page_and_one_when_empty() {
        let page = Page { width: 612.0, height: 792.0, blocks: vec![block("Hello & <bye>", 50.0, 700.0, false)], ..Page::default() };
        let bytes = xlsx(&[page.clone(), page], "Report");
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("xl/worksheets/sheet1.xml") && text.contains("xl/worksheets/sheet2.xml"));
        let empty = xlsx(&[], "Nothing");
        assert!(String::from_utf8_lossy(&empty).contains("xl/worksheets/sheet1.xml"));
        let xml = sheet_xml(&page_sheet(&Page { blocks: vec![block("Hello & <bye>", 50.0, 700.0, false)], ..Page::default() }, 10.0));
        assert!(xml.contains("Hello &amp; &lt;bye&gt;"), "{xml}");
    }

    #[test]
    fn escape_like_text_and_overlong_cells_are_kept_honest() {
        assert_eq!(sml_text("id_x0041_ and _x12_"), "id_x005F_x0041_ and _x12_");
        let page = Page { blocks: vec![block("A_x0041_", 50.0, 700.0, false)], ..Page::default() };
        let xml = sheet_xml(&page_sheet(&page, 10.0));
        assert!(xml.contains(">A_x005F_x0041_<"), "{xml}");
        let long = "x".repeat(MAX_CELL_CHARS + 5);
        let pages = [Page::default(), Page { blocks: vec![block(&long, 50.0, 700.0, false)], ..Page::default() }];
        let (_, truncated) = xlsx_checked(&pages, "Long");
        assert_eq!(truncated, vec![1], "the page with the cut cell is reported");
    }

    #[test]
    fn a_spanning_header_cell_is_merged() {
        let sheet = Sheet {
            rows: vec![
                vec![Some(XCell { value: Value::Text("Year".into()), bold: true, span: 2 }), None],
                vec![
                    Some(XCell { value: Value::Number(1.0), bold: false, span: 1 }),
                    Some(XCell { value: Value::Number(2.0), bold: false, span: 1 }),
                ],
            ],
            truncated: false,
        };
        let xml = sheet_xml(&sheet);
        assert!(xml.contains("<mergeCells count=\"1\"><mergeCell ref=\"A1:B1\"/></mergeCells>"), "{xml}");
    }
}
