//! Drawing many marks straight into pixels, for raster output.
//!
//! Writing a large scatter plot as SVG, then parsing and drawing it path by
//! path, takes most of the time spent saving it as PNG. Instead, each marker
//! shape is drawn once into a [`Stamp`], which is blended into a [`Layer`]
//! at every point. The layer goes into the SVG as a single image, so that it
//! stays in its place among the other elements, and inside their clipping.

use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ExtendedColorType, ImageEncoder};
use svg::node::element::Image;
use tiny_skia::{FillRule, LineJoin, Mask, Path, Pixmap, Stroke, Transform};

use crate::style::Color;
use crate::transform::Rectangle;

/// Subpixel positions in each direction that stamps are made for, so that
/// markers land within `1 / (2 * SUBPIXELS)` pixel of their place.
pub(crate) const SUBPIXELS: u32 = 4;

/// The pixels a marker covers, around a point.
pub(crate) struct Stamp {
    fill: Option<Mask>,
    stroke: Option<Mask>,
    /// Offset of the masks from the pixel the point is in.
    left: i32,
    top: i32,
}

impl Stamp {
    /// Draw `outline`, filled if `filled` and stroked `stroke_width` pixels
    /// wide if that is positive, centered at `(dx, dy)` within a pixel.
    pub(crate) fn new(
        outline: &Path,
        filled: bool,
        stroke_width: f64,
        (dx, dy): (f64, f64),
    ) -> Self {
        let stroke = (stroke_width > 0.0)
            .then(|| {
                let stroke = Stroke {
                    width: stroke_width as f32,
                    line_join: LineJoin::Round,
                    ..Stroke::default()
                };
                outline.stroke(&stroke, 1.0)
            })
            .flatten();
        let bounds = [filled.then_some(outline), stroke.as_ref()]
            .into_iter()
            .flatten()
            .map(Path::bounds)
            .reduce(|a, b| {
                tiny_skia::Rect::from_ltrb(
                    a.left().min(b.left()),
                    a.top().min(b.top()),
                    a.right().max(b.right()),
                    a.bottom().max(b.bottom()),
                )
                .unwrap_or(a)
            });
        let Some(bounds) = bounds else {
            return Self {
                fill: None,
                stroke: None,
                left: 0,
                top: 0,
            };
        };
        // NOTE: One pixel of room on each side, for anti-aliasing
        let left = (bounds.left() as f64 + dx).floor() as i32 - 1;
        let top = (bounds.top() as f64 + dy).floor() as i32 - 1;
        let width = ((bounds.right() as f64 + dx).ceil() as i32 + 1 - left) as u32;
        let height = ((bounds.bottom() as f64 + dy).ceil() as i32 + 1 - top) as u32;
        let transform =
            Transform::from_translate((dx - left as f64) as f32, (dy - top as f64) as f32);
        let mask = |path: &Path| {
            let mut mask = Mask::new(width, height)?;
            mask.fill_path(path, FillRule::Winding, true, transform);
            Some(mask)
        };
        Self {
            fill: filled.then(|| mask(outline)).flatten(),
            stroke: stroke.as_ref().and_then(mask),
            left,
            top,
        }
    }
}

/// The pixel a point is in, and the index of the subpixel stamp nearest to it.
pub(crate) fn snap((x, y): (f64, f64)) -> ((i32, i32), usize) {
    let snap = |v: f64| {
        let steps = (v * SUBPIXELS as f64).round() as i64;
        let pixel = steps.div_euclid(SUBPIXELS as i64);
        (pixel as i32, steps.rem_euclid(SUBPIXELS as i64) as usize)
    };
    let ((px, sx), (py, sy)) = (snap(x), snap(y));
    ((px, py), sy * SUBPIXELS as usize + sx)
}

/// The subpixel offsets that [`snap`] indexes, in order.
pub(crate) fn subpixel_offsets() -> impl Iterator<Item = (f64, f64)> {
    let step = |i: u32| i as f64 / SUBPIXELS as f64;
    (0..SUBPIXELS).flat_map(move |y| (0..SUBPIXELS).map(move |x| (step(x), step(y))))
}

/// Pixels covering part of the figure, one per SVG unit.
pub(crate) struct Layer {
    pixmap: Pixmap,
    left: i32,
    top: i32,
}

impl Layer {
    /// A transparent layer covering the whole pixels touched by `area`, or
    /// `None` if it is empty.
    pub(crate) fn new(area: Rectangle) -> Option<Self> {
        let left = area.x.floor() as i32;
        let top = area.y.floor() as i32;
        let right = area.right().ceil() as i32;
        let bottom = area.bottom().ceil() as i32;
        let pixmap = Pixmap::new(
            (right - left).try_into().ok()?,
            (bottom - top).try_into().ok()?,
        )?;
        Some(Self { pixmap, left, top })
    }

    /// Blend `stamp` at `pixel`, its fill in `fill` and its outline in `stroke`.
    pub(crate) fn draw(&mut self, stamp: &Stamp, pixel: (i32, i32), fill: Color, stroke: Color) {
        let origin = (
            pixel.0 + stamp.left - self.left,
            pixel.1 + stamp.top - self.top,
        );
        if let Some(mask) = &stamp.fill {
            self.blend(mask, origin, fill);
        }
        if let Some(mask) = &stamp.stroke {
            self.blend(mask, origin, stroke);
        }
    }

    /// Source-over blend `color` over the pixels from `top_left` up to, but
    /// not including, `bottom_right`.
    pub(crate) fn fill(&mut self, top_left: (i32, i32), bottom_right: (i32, i32), color: Color) {
        let Some(src) = premultiplied(color) else {
            return;
        };
        let (width, height) = (self.pixmap.width() as i32, self.pixmap.height() as i32);
        let (x0, x1) = (
            (top_left.0 - self.left).clamp(0, width),
            (bottom_right.0 - self.left).clamp(0, width),
        );
        let (y0, y1) = (
            (top_left.1 - self.top).clamp(0, height),
            (bottom_right.1 - self.top).clamp(0, height),
        );
        let pixels = self.pixmap.data_mut();
        for y in y0..y1 {
            let row = (y * width) as usize * 4;
            let dst = &mut pixels[row + x0 as usize * 4..row + x1 as usize * 4];
            for pixel in dst.as_chunks_mut::<4>().0 {
                over(pixel, src, 255);
            }
        }
    }

    /// Source-over blend `color`, with `mask` as coverage, at `origin`.
    fn blend(&mut self, mask: &Mask, origin: (i32, i32), color: Color) {
        let Some(src) = premultiplied(color) else {
            return;
        };

        let (width, height) = (self.pixmap.width() as i32, self.pixmap.height() as i32);
        let (mask_width, mask_height) = (mask.width() as i32, mask.height() as i32);
        // NOTE: Only the part of the mask inside the layer
        let (x0, x1) = ((-origin.0).max(0), (width - origin.0).min(mask_width));
        let (y0, y1) = ((-origin.1).max(0), (height - origin.1).min(mask_height));
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let pixels = self.pixmap.data_mut();
        for y in y0..y1 {
            let coverage = &mask.data()[(y * mask_width) as usize..][x0 as usize..x1 as usize];
            let row = ((origin.1 + y) * width + origin.0 + x0) as usize * 4;
            let dst = &mut pixels[row..row + coverage.len() * 4];
            for (k, pixel) in coverage.iter().zip(dst.as_chunks_mut::<4>().0) {
                over(pixel, src, *k as u32);
            }
        }
    }

    /// The layer as an SVG image in its place, at one pixel per unit.
    pub(crate) fn into_image(self) -> Image {
        let (width, height) = (self.pixmap.width(), self.pixmap.height());
        let rgba: Vec<u8> = self
            .pixmap
            .pixels()
            .iter()
            .flat_map(|p| {
                let c = p.demultiply();
                [c.red(), c.green(), c.blue(), c.alpha()]
            })
            .collect();
        let mut png = Vec::new();
        // NOTE: The image is decoded again right away, so encode it fast
        PngEncoder::new_with_quality(&mut png, CompressionType::Fast, FilterType::Sub)
            .write_image(&rgba, width, height, ExtendedColorType::Rgba8)
            .expect("encoding PNG into memory");
        Image::new()
            .set("x", self.left)
            .set("y", self.top)
            .set("width", width)
            .set("height", height)
            .set("image-rendering", "optimizeSpeed")
            .set("href", format!("data:image/png;base64,{}", base64(&png)))
    }
}

/// `color` as premultiplied 8-bit channels, or `None` if it is transparent.
fn premultiplied(color: Color) -> Option<[u32; 4]> {
    let alpha = color.a.clamp(0.0, 1.0);
    if alpha == 0.0 {
        return None;
    }
    let channel = |c: f64| (c.clamp(0.0, 1.0) * alpha * 255.0).round() as u32;
    Some([
        channel(color.r),
        channel(color.g),
        channel(color.b),
        (alpha * 255.0).round() as u32,
    ])
}

/// Source-over blend the premultiplied `src` over `pixel`, with coverage `k`
/// out of 255.
fn over(pixel: &mut [u8; 4], src: [u32; 4], k: u32) {
    if k == 0 {
        return;
    }
    if k == 255 && src[3] == 255 {
        *pixel = src.map(|c| c as u8);
        return;
    }
    let s = src.map(|c| div255(c * k));
    let inverse = 255 - s[3];
    for (d, s) in pixel.iter_mut().zip(s) {
        *d = (s + div255(*d as u32 * inverse)) as u8;
    }
}

/// `x / 255`, rounded, for `x` up to `255 * 255`.
fn div255(x: u32) -> u32 {
    let x = x + 128;
    (x + (x >> 8)) >> 8
}

fn base64(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | (*b as u32) << (16 - 8 * i));
        for i in 0..4 {
            out.push(if i <= chunk.len() {
                DIGITS[(n >> (18 - 6 * i) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_base64() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn divides_by_255() {
        for x in 0..=255 * 255 {
            assert_eq!(div255(x), (x as f64 / 255.0).round() as u32, "{x}");
        }
    }

    #[test]
    fn snaps_to_subpixels() {
        assert_eq!(snap((2.0, 3.0)), ((2, 3), 0));
        assert_eq!(snap((2.25, 3.5)), ((2, 3), 2 * SUBPIXELS as usize + 1));
        assert_eq!(snap((2.9, -0.1)), ((3, 0), 0));
        assert_eq!(snap((-0.3, 0.0)), ((-1, 0), 3));
        let offsets: Vec<_> = subpixel_offsets().collect();
        assert_eq!(offsets[2 * SUBPIXELS as usize + 1], (0.25, 0.5));
    }

    #[test]
    fn blends_opaque_and_translucent_colors() {
        let mut layer = Layer::new(Rectangle::new(0.0, 0.0, 10.0, 10.0)).unwrap();
        let mut square = tiny_skia::PathBuilder::new();
        square.push_rect(tiny_skia::Rect::from_ltrb(-2.0, -2.0, 2.0, 2.0).unwrap());
        let stamp = Stamp::new(&square.finish().unwrap(), true, 0.0, (0.0, 0.0));
        let red = Color::rgb(1.0, 0.0, 0.0);
        layer.draw(&stamp, (5, 5), red, red);
        layer.draw(&stamp, (5, 5), Color::rgba(0.0, 0.0, 1.0, 0.5), red);
        let pixel = layer.pixmap.pixel(4, 4).unwrap().demultiply();
        assert_eq!((pixel.red(), pixel.blue(), pixel.alpha()), (127, 128, 255));
        assert_eq!(layer.pixmap.pixel(1, 1).unwrap().alpha(), 0);
    }

    #[test]
    fn clips_stamps_to_the_layer() {
        let mut layer = Layer::new(Rectangle::new(0.0, 0.0, 4.0, 4.0)).unwrap();
        let mut builder = tiny_skia::PathBuilder::new();
        builder.push_circle(0.0, 0.0, 3.0);
        let stamp = Stamp::new(&builder.finish().unwrap(), true, 1.0, (0.5, 0.5));
        let black = Color::rgb(0.0, 0.0, 0.0);
        for pixel in [(-1, -1), (0, 3), (5, 5), (-100, 100)] {
            layer.draw(&stamp, pixel, black, black);
        }
        assert_eq!(layer.pixmap.pixel(0, 0).unwrap().alpha(), 255);
    }

    #[test]
    fn fills_rectangles_within_the_layer() {
        let mut layer = Layer::new(Rectangle::new(10.0, 10.0, 4.0, 4.0)).unwrap();
        let red = Color::rgb(1.0, 0.0, 0.0);
        layer.fill((8, 8), (12, 11), red);
        layer.fill((12, 12), (12, 20), red);
        let alpha = |x, y| layer.pixmap.pixel(x, y).unwrap().alpha();
        assert_eq!((alpha(0, 0), alpha(1, 0), alpha(0, 1)), (255, 255, 0));
        assert_eq!((alpha(2, 0), alpha(2, 2)), (0, 0));
    }
}
