//! What a print reads from a document, taken from the session at once so that the print-ready
//! PDF can be built on another thread ([`PrintSource::build`]): rendering every page as a
//! picture, or laying out a long document, can take minutes, and the window stays usable
//! meanwhile.

use std::sync::Arc;

use pdfcraft_render::Layer;

use crate::export::ExportSource;
use crate::{EditError, SignatureInfo, StatusCaptions, guard, print, print_layer_states, print_raster, set_default_layer_state};

/// Why a print being built ended early: it was stopped ([`PrintSource::build_unless`]).
pub const PRINT_STOPPED: &str = "the print was stopped before it was ready";

/// A document's print, ready to build away from the session ([`crate::Session::print_source`]).
/// It holds its own copies of what it reads, so the document may be edited or closed while it
/// is built, and the print is of the document as it was when this was taken.
pub struct PrintSource {
    settings: print::Settings,
    what: What,
}

enum What {
    /// Print as image (asked for, or the only print the document allows): the pages as
    /// displayed, and the layers as they are shown.
    Pictures { src: ExportSource, layers: Vec<Layer>, raster: print::Raster },
    /// The pages as vectors.
    Vectors {
        cos: Cos,
        layers: Vec<Layer>,
        /// The Layers panel (or a set-layer action) changed a layer, so the print follows the
        /// layers as shown.
        layers_changed: bool,
        /// The signatures whose verdict the page shows, with the words drawn for them.
        signatures: Option<(Arc<Vec<SignatureInfo>>, Arc<StatusCaptions>)>,
    },
}

/// The document to print as vectors: the editor's copy, or the file, opened when built.
enum Cos {
    Open(Box<pdfcraft_cos::Document>),
    File(Arc<Vec<u8>>, Option<String>),
}

impl PrintSource {
    pub(crate) fn pictures(src: ExportSource, layers: Vec<Layer>, raster: print::Raster, settings: &print::Settings) -> Self {
        Self { settings: settings.clone(), what: What::Pictures { src, layers, raster } }
    }

    pub(crate) fn vectors(
        doc: Option<pdfcraft_cos::Document>,
        file: (Arc<Vec<u8>>, Option<String>),
        layers: Vec<Layer>,
        layers_changed: bool,
        signatures: Option<(Arc<Vec<SignatureInfo>>, Arc<StatusCaptions>)>,
        settings: &print::Settings,
    ) -> Self {
        let cos = match doc {
            Some(d) => Cos::Open(Box::new(d)),
            None => Cos::File(file.0, file.1),
        };
        Self { settings: settings.clone(), what: What::Vectors { cos, layers, layers_changed, signatures } }
    }

    /// The print-ready PDF (sheets laid out for the paper; see `pdfcraft-print`). This is the
    /// slow part of a print, and needs nothing from the session.
    pub fn build(self) -> Result<Vec<u8>, EditError> {
        self.build_unless(&|| false)
    }

    /// [`Self::build`], given up once `stopped` says so (a print cancelled while it is being
    /// built): it is asked before the build starts and before each page printed as an image,
    /// and the build then ends with [`PRINT_STOPPED`].
    pub fn build_unless(self, stopped: &dyn Fn() -> bool) -> Result<Vec<u8>, EditError> {
        if stopped() {
            return Err(EditError::Print(PRINT_STOPPED.into()));
        }
        let settings = self.settings;
        match self.what {
            What::Pictures { src, layers, raster } => {
                // The pages used become pictures first, then the picture document is imposed in
                // their place (its page k is the k-th distinct source page used).
                let mut distinct: Vec<usize> = Vec::new();
                for &p in &settings.pages {
                    if !distinct.contains(&p) {
                        distinct.push(p);
                    }
                }
                let bytes =
                    print_raster::rasterize_within(&src, &layers, &distinct, &raster, settings.content, print_raster::RASTER_MEMORY_LIMIT, stopped)
                        .map_err(EditError::Print)?;
                let pictures = pdfcraft_cos::Document::open(Arc::new(bytes)).map_err(|e| EditError::Print(e.to_string()))?;
                let remapped = print::Settings {
                    pages: settings.pages.iter().map(|p| distinct.iter().position(|d| d == p).unwrap_or(0)).collect(),
                    content: print::Content::Document,
                    raster: None,
                    ..settings
                };
                pdfcraft_print::impose(&pictures, &remapped).map_err(|e| EditError::Print(e.to_string()))
            }
            What::Vectors { cos, layers, layers_changed, signatures } => {
                let mut cos = match cos {
                    Cos::Open(c) => *c,
                    Cos::File(bytes, password) => {
                        pdfcraft_cos::Document::open_with_password(bytes, password.as_deref()).map_err(|e| EditError::Write(e.to_string()))?
                    }
                };
                // Comments and fields without an appearance print as the page shows them (and as
                // Print as Image already printed them): the vector print drew only appearance
                // streams, so a text box without one was on screen but not on paper. ISO 32000-2
                // §12.5.3: an annotation with the Print flag is printed.
                if let Some(displayed) = guard(|| crate::document::as_displayed(&cos)).ok().flatten() {
                    cos = displayed;
                }
                // #3046: the layers print as they are shown. Once the Layers panel (or a
                // set-layer action) has changed one, the print copy's default configuration says
                // which are on, so a hidden layer stays off on paper too; untouched, the
                // document's own configuration prints. On top of either, the configuration's auto
                // state for the Print event sets the layers it names (`print_layer_states`), as
                // printing does in a viewer (ISO 32000-2 §8.11.4.4).
                if let Some(printed) = print_layer_states(&cos, &layers) {
                    set_default_layer_state(&mut cos, &printed);
                } else if layers_changed {
                    set_default_layer_state(&mut cos, &layers);
                }
                // Signature states as the screen shows them, so not when its display copy could
                // not be written. This copy is only printed, never saved.
                if let Some((signatures, captions)) = signatures {
                    let _ = pdfcraft_sign::show_status_layers(&mut cos, &mut signatures.to_vec(), &captions);
                }
                pdfcraft_print::impose(&cos, &settings).map_err(|e| EditError::Print(e.to_string()))
            }
        }
    }
}
