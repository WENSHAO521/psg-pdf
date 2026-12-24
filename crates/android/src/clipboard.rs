//! Android's clipboard with `arboard`'s names.

use std::borrow::Cow;

use serde_json::{Value, json};

/// Why the clipboard couldn't be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The clipboard holds nothing of the kind asked for.
    ContentNotAvailable,
    /// The picture couldn't be read or written.
    ConversionFailure,
    /// Android refused, with its reason.
    Unknown {
        /// What went wrong.
        description: String,
    },
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ContentNotAvailable => f.write_str("the clipboard has nothing of that kind"),
            Self::ConversionFailure => f.write_str("the clipboard picture couldn't be converted"),
            Self::Unknown { description } => f.write_str(description),
        }
    }
}

impl std::error::Error for Error {}

fn refused(description: String) -> Error {
    Error::Unknown { description }
}

/// A picture as 8-bit RGBA, row by row.
#[derive(Clone, Debug)]
pub struct ImageData<'a> {
    /// Pixels across.
    pub width: usize,
    /// Pixels down.
    pub height: usize,
    /// `width * height * 4` bytes.
    pub bytes: Cow<'a, [u8]>,
}

/// The largest picture taken from the clipboard, in pixels (a 100-megapixel photo).
const MAX_PIXELS: usize = 100_000_000;

/// The system clipboard.
#[derive(Debug, Default)]
pub struct Clipboard(());

impl Clipboard {
    /// The clipboard; Android's is always there.
    ///
    /// # Errors
    /// Never; the result is `arboard`'s.
    pub fn new() -> Result<Self, Error> {
        Ok(Self(()))
    }

    /// The text on the clipboard.
    ///
    /// # Errors
    /// When it holds no text or Android refused.
    pub fn get_text(&mut self) -> Result<String, Error> {
        let answer = crate::request("clipboard_text", &Value::Null).map_err(refused)?;
        answer.get("text").and_then(Value::as_str).map(str::to_string).ok_or(Error::ContentNotAvailable)
    }

    /// Puts text on the clipboard.
    ///
    /// # Errors
    /// When Android refused.
    pub fn set_text<'a>(&mut self, text: impl Into<Cow<'a, str>>) -> Result<(), Error> {
        crate::request("clipboard_set_text", &json!({ "text": text.into() })).map(|_| ()).map_err(refused)
    }

    /// What `arboard` calls the start of a copy with more than one format.
    pub fn set(&mut self) -> Set {
        Set(())
    }

    /// The picture on the clipboard.
    ///
    /// # Errors
    /// When it holds no picture, or one that is too large or damaged.
    pub fn get_image(&mut self) -> Result<ImageData<'static>, Error> {
        let answer = crate::request("clipboard_image", &Value::Null).map_err(refused)?;
        let path = answer.get("path").and_then(Value::as_str).ok_or(Error::ContentNotAvailable)?;
        let image = std::fs::read(path).ok().and_then(|png| decode(&png)).ok_or(Error::ConversionFailure);
        // The activity's own temporary copy.
        let _ = std::fs::remove_file(path);
        image
    }

    /// Puts a picture on the clipboard.
    ///
    /// # Errors
    /// When its bytes don't match its size or Android refused.
    pub fn set_image(&mut self, image: ImageData<'_>) -> Result<(), Error> {
        let png = encode(&image).ok_or(Error::ConversionFailure)?;
        let answer = crate::request("clipboard_image_file", &Value::Null).map_err(refused)?;
        let path = answer.get("path").and_then(Value::as_str).ok_or(Error::ConversionFailure)?;
        std::fs::write(path, png).map_err(|e| refused(e.to_string()))?;
        crate::request("clipboard_set_image", &json!({ "path": path })).map(|_| ()).map_err(refused)
    }
}

/// A copy with more than one format; see [`Clipboard::set`].
#[derive(Debug)]
pub struct Set(());

impl Set {
    /// Puts formatted text on the clipboard, with `plain` for apps that take only text.
    ///
    /// # Errors
    /// When Android refused.
    pub fn html<'a>(self, html: impl Into<Cow<'a, str>>, plain: Option<impl Into<Cow<'a, str>>>) -> Result<(), Error> {
        let plain = plain.map(Into::into).unwrap_or_default();
        crate::request("clipboard_set_text", &json!({ "text": plain, "html": html.into() })).map(|_| ()).map_err(refused)
    }

    /// Android has no copied files: other apps take a picture or text.
    ///
    /// # Errors
    /// Always.
    pub fn file_list(self, _paths: &[impl AsRef<std::path::Path>]) -> Result<(), Error> {
        Err(refused("Android can't copy a file; copy the picture itself, or save it".into()))
    }
}

fn encode(image: &ImageData<'_>) -> Option<Vec<u8>> {
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, u32::try_from(image.width).ok()?, u32::try_from(image.height).ok()?);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().ok()?.write_image_data(&image.bytes).ok()?;
    Some(png)
}

/// The activity always writes 8-bit PNG, with or without alpha.
fn decode(bytes: &[u8]) -> Option<ImageData<'static>> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().ok()?;
    let (width, height) = (usize::try_from(reader.info().width).ok()?, usize::try_from(reader.info().height).ok()?);
    if width.checked_mul(height).is_none_or(|pixels| pixels > MAX_PIXELS) {
        return None;
    }
    let mut pixels = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut pixels).ok()?;
    pixels.truncate(frame.buffer_size());
    let bytes = match frame.color_type {
        png::ColorType::Rgba => pixels,
        png::ColorType::GrayscaleAlpha => pixels.as_chunks::<2>().0.iter().flat_map(|&[grey, alpha]| [grey, grey, grey, alpha]).collect(),
        _ => return None,
    };
    Some(ImageData { width, height, bytes: bytes.into() })
}
