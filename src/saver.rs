//! Encoders for the output formats.

use std::path::Path;
use std::str::FromStr;

use image::{ExtendedColorType, ImageEncoder};
use svg2pdf::{ConversionOptions, PageOptions};

use crate::error::{Error, Result};

/// A file format a figure can be saved in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageFormat {
    Svg,
    Png,
    Jpeg,
    WebP,
    /// Animated through a turn of 3D axes that turn; see [`Figure::to_avif`](crate::Figure::to_avif).
    Avif,
    Pdf,
}

impl ImageFormat {
    /// The format named by the extension of `path`.
    pub fn from_path(path: &Path) -> Result<Self> {
        let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        extension.parse()
    }
}

impl FromStr for ImageFormat {
    type Err = Error;

    /// Parse a file extension, ignoring case: `svg`, `png`, `jpg` or `jpeg`,
    /// `webp`, `avif`, or `pdf`.
    fn from_str(s: &str) -> Result<Self> {
        match s.to_ascii_lowercase().as_str() {
            "svg" => Ok(ImageFormat::Svg),
            "png" => Ok(ImageFormat::Png),
            "jpg" | "jpeg" => Ok(ImageFormat::Jpeg),
            "webp" => Ok(ImageFormat::WebP),
            "avif" => Ok(ImageFormat::Avif),
            "pdf" => Ok(ImageFormat::Pdf),
            _ => Err(Error::UnsupportedFormat(s.to_string())),
        }
    }
}

fn render_error(err: impl std::fmt::Display) -> Error {
    Error::Render(err.to_string())
}

pub fn encode_png(rgba: &[u8], width: u32, height: u32) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(rgba, width, height, ExtendedColorType::Rgba8)
        .map_err(render_error)?;
    Ok(out)
}

pub fn encode_webp(rgba: &[u8], width: u32, height: u32) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    image::codecs::webp::WebPEncoder::new_lossless(&mut out)
        .write_image(rgba, width, height, ExtendedColorType::Rgba8)
        .map_err(render_error)?;
    Ok(out)
}

/// JPEG has no alpha channel, so transparent pixels are blended over white.
pub fn encode_jpeg(rgba: &[u8], width: u32, height: u32) -> Result<Vec<u8>> {
    let (pixels, _) = rgba.as_chunks::<4>();
    let rgb: Vec<u8> = pixels
        .iter()
        .flat_map(|&[r, g, b, a]| {
            let a = a as f64 / 255.0;
            let blend = |c: u8| (c as f64 * a + 255.0 * (1.0 - a)).round() as u8;
            [blend(r), blend(g), blend(b)]
        })
        .collect();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 95)
        .write_image(&rgb, width, height, ExtendedColorType::Rgb8)
        .map_err(render_error)?;
    Ok(out)
}

pub fn encode_pdf(svg: &str) -> Result<Vec<u8>> {
    let options = usvg::Options {
        fontdb: crate::text::system_fonts(),
        ..Default::default()
    };
    let tree = usvg::Tree::from_str(svg, &options).map_err(render_error)?;
    svg2pdf::to_pdf(&tree, ConversionOptions::default(), PageOptions::default())
        .map_err(render_error)
}
