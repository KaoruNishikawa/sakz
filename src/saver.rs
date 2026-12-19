//! Encoders for the output formats.

use image::{ExtendedColorType, ImageEncoder};
use svg2pdf::{ConversionOptions, PageOptions};

use crate::error::{Error, Result};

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
    let rgb: Vec<u8> = rgba
        .chunks_exact(4)
        .flat_map(|p| {
            let a = p[3] as f64 / 255.0;
            let blend = |c: u8| (c as f64 * a + 255.0 * (1.0 - a)).round() as u8;
            [blend(p[0]), blend(p[1]), blend(p[2])]
        })
        .collect();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 95)
        .write_image(&rgb, width, height, ExtendedColorType::Rgb8)
        .map_err(render_error)?;
    Ok(out)
}

pub fn encode_pdf(svg: &str) -> Result<Vec<u8>> {
    let mut options = svg2pdf::usvg::Options::default();
    options.fontdb_mut().load_system_fonts();
    let tree = svg2pdf::usvg::Tree::from_str(svg, &options).map_err(render_error)?;
    svg2pdf::to_pdf(&tree, ConversionOptions::default(), PageOptions::default())
        .map_err(render_error)
}
