//! Reading order: the tags that draw content on a page, numbered as a screen reader reaches
//! them, with the box each one covers on the page.

use crate::Document;
use pdfcraft_cos::ObjRef;

/// One tag on a page, in reading order.
#[derive(Clone, Debug, PartialEq)]
pub struct ReadingBlock {
    pub object: ObjRef,
    pub kind: String,
    pub title: Option<String>,
    /// The box around what the tag draws on the page, in user space; `None` when its content draws
    /// nothing visible (white space, or content clipped off the page).
    pub rect: Option<[f64; 4]>,
}

impl Document {
    /// The tags that draw content on the 0-based `page`, in reading order. Empty for an untagged
    /// document or a page out of range.
    pub fn reading_order(&self, page: usize) -> Result<Vec<ReadingBlock>, String> {
        crate::guard(|| self.reading_order_inner(page))?
    }

    fn reading_order_inner(&self, page: usize) -> Result<Vec<ReadingBlock>, String> {
        let Some(editor) = self.editor.as_ref() else { return Ok(Vec::new()) };
        let Some(info) = self.info.pages.get(page) else { return Ok(Vec::new()) };
        let items = crate::a11y::reading_order(&editor.cos, page);
        if items.is_empty() {
            return Ok(Vec::new());
        }
        let mut renderer = pdfcraft_render::PageRenderer::new(self.bytes.clone(), self.config.clone());
        let boxes = renderer.mark_boxes(page)?;
        Ok(items
            .into_iter()
            .map(|item| {
                let view = item
                    .mcids
                    .iter()
                    .filter_map(|m| i32::try_from(*m).ok())
                    .filter_map(|m| boxes.get(&m))
                    .fold(None::<[f32; 4]>, |acc, r| Some(acc.map_or(*r, |a| [a[0].min(r[0]), a[1].min(r[1]), a[2].max(r[2]), a[3].max(r[3])])));
                let rect = view.map(|v| info.view_rect_to_user(v).map(f64::from)).filter(|r| r.iter().all(|x| x.is_finite()));
                ReadingBlock { object: item.object, kind: item.kind, title: item.title, rect }
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use crate::a11y::TagPlacement;
    use crate::{Edit, Session};
    use std::sync::Arc;

    fn pdf(objs: &[&str]) -> Vec<u8> {
        let mut out = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (i, o) in objs.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
        }
        let xref = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
        for o in offsets {
            out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
        out
    }

    /// A heading drawn near the bottom of the page, a paragraph near the top and a picture-like
    /// rectangle, tagged heading first: reading order is the tags', not where things are drawn.
    fn fixture() -> Vec<u8> {
        let content = "/H1 << /MCID 0 >> BDC BT /F1 20 Tf 20 40 Td (Late) Tj ET EMC \
                       /P << /MCID 1 >> BDC BT /F1 10 Tf 20 170 Td (Top) Tj ET EMC \
                       /Figure << /MCID 2 >> BDC 0 0 1 rg 120 80 40 30 re f EMC \
                       /P << /MCID 3 >> BDC BT 3 Tr /F1 10 Tf 20 100 Td ( ) Tj ET EMC";
        let stream = format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len());
        pdf(&[
            "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 6 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 200 200] >>",
            "<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>",
            &stream,
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
            "<< /Type /StructTreeRoot /K 7 0 R >>",
            "<< /S /Document /K [8 0 R 9 0 R 10 0 R 11 0 R] >>",
            "<< /S /H1 /P 7 0 R /Pg 3 0 R /K 0 >>",
            "<< /S /P /P 7 0 R /Pg 3 0 R /K 1 /T (Opening) >>",
            "<< /S /Figure /P 7 0 R /Pg 3 0 R /K 2 >>",
            "<< /S /P /P 7 0 R /Pg 3 0 R /K 3 >>",
        ])
    }

    /// A figure whose property list is named in the page's resources (`/Figure /P0 BDC`), and a
    /// large one clipped to a small window: each box is what the page shows.
    #[test]
    fn named_property_lists_and_clips_shape_the_boxes() {
        let content = "/Figure /P0 BDC 0 0 1 rg 20 20 30 30 re f EMC \
                       /Figure << /MCID 1 >> BDC q 100 100 20 20 re W n 0 1 0 rg 0 0 200 200 re f Q EMC \
                       /Figure << /MCID 2 >> BDC q 0 0 1 1 re W n 1 0 0 rg 150 150 40 40 re f Q EMC";
        let stream = format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len());
        let bytes = pdf(&[
            "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 5 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 200 200] >>",
            "<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Resources << /Properties << /P0 << /MCID 0 >> >> >> >>",
            &stream,
            "<< /Type /StructTreeRoot /K [6 0 R 7 0 R 8 0 R] >>",
            "<< /S /Figure /Pg 3 0 R /K 0 >>",
            "<< /S /Figure /Pg 3 0 R /K 1 >>",
            "<< /S /Figure /Pg 3 0 R /K 2 >>",
        ]);
        let mut s = Session::new();
        let id = s.open("clip.pdf", None, Arc::new(bytes), None).unwrap();
        let blocks = s.get(id).unwrap().reading_order(0).unwrap();
        assert_eq!(blocks.len(), 3);
        let named = blocks[0].rect.expect("the named property list's MCID has its box");
        assert!((named[0] - 20.0).abs() < 0.5 && (named[3] - 50.0).abs() < 0.5, "{named:?}");
        let clipped = blocks[1].rect.unwrap();
        assert!((clipped[0] - 100.0).abs() < 0.5 && (clipped[2] - 120.0).abs() < 0.5 && (clipped[3] - 120.0).abs() < 0.5, "{clipped:?}");
        assert_eq!(blocks[2].rect, None, "content clipped away entirely draws nothing");
    }

    #[test]
    fn reading_order_numbers_the_tags_in_structure_order_with_their_boxes() {
        let mut s = Session::new();
        let id = s.open("order.pdf", None, Arc::new(fixture()), None).unwrap();
        let blocks = s.get(id).unwrap().reading_order(0).unwrap();
        let kinds: Vec<&str> = blocks.iter().map(|b| b.kind.as_str()).collect();
        // The Document tag owns no content of its own, so it is no block.
        assert_eq!(kinds, ["H1", "P", "Figure", "P"]);
        assert_eq!(blocks[1].title.as_deref(), Some("Opening"));
        // In user space (y up): the heading sits low on the page, the paragraph high.
        let h1 = blocks[0].rect.unwrap();
        let p = blocks[1].rect.unwrap();
        assert!(h1[1] < 60.0 && h1[3] > 40.0, "{h1:?}");
        assert!(p[1] > 160.0 && p[0] >= 19.0, "{p:?}");
        let figure = blocks[2].rect.unwrap();
        assert!((figure[0] - 120.0).abs() < 0.5 && (figure[1] - 80.0).abs() < 0.5, "{figure:?}");
        assert!((figure[2] - 160.0).abs() < 0.5 && (figure[3] - 110.0).abs() < 0.5, "{figure:?}");
        // Invisible text still has a place where a reader is told it is.
        assert!(blocks[3].rect.is_some());

        // Moving a tag changes the numbering.
        s.apply(id, Edit::MoveTag { object: blocks[0].object, anchor: blocks[1].object, placement: TagPlacement::After }).unwrap();
        let kinds: Vec<String> = s.get(id).unwrap().reading_order(0).unwrap().into_iter().map(|b| b.title.unwrap_or(b.kind)).collect();
        assert_eq!(kinds, ["Opening", "H1", "Figure", "P"]);

        // Out of range, or untagged: nothing to number.
        assert!(s.get(id).unwrap().reading_order(5).unwrap().is_empty());
        let (s2, plain) = crate::tests::session_with(1);
        assert!(s2.get(plain).unwrap().reading_order(0).unwrap().is_empty());
    }
}
