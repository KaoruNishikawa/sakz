//! Text: titles, axis labels and tick labels.

use std::sync::{Arc, OnceLock};

use svg::node::element::Text as SvgText;
use svg::node::Blob;

use crate::artists::px;
use crate::style::Color;

/// Fonts to try, in order: the serif fonts matplotlib tries first, then
/// common ones, then the system's serif font.
pub(crate) const FONT_FAMILY: &str =
    "DejaVu Serif, Bitstream Vera Serif, Times New Roman, Times, Liberation Serif, serif";

/// Width of an average glyph, as a fraction of the font size. Text is not
/// measured, so layout that depends on text width uses this estimate.
const AVERAGE_GLYPH_WIDTH: f64 = 0.6;

/// Text with optional superscripts, such as `10⁻³`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RichText {
    spans: Vec<Span>,
}

#[derive(Clone, Debug, PartialEq)]
struct Span {
    text: String,
    superscript: bool,
}

impl RichText {
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            spans: vec![Span {
                text: text.into(),
                superscript: false,
            }],
        }
    }

    /// `base` raised to `exponent`, like `10²`.
    pub fn power(base: impl Into<String>, exponent: impl Into<String>) -> Self {
        let mut text = Self::plain(base);
        text.spans.push(Span {
            text: exponent.into(),
            superscript: true,
        });
        text
    }

    pub fn is_empty(&self) -> bool {
        self.spans.iter().all(|s| s.text.is_empty())
    }

    /// The text without formatting, such as `10^-3`.
    pub fn to_plain_string(&self) -> String {
        self.spans
            .iter()
            .map(|s| {
                if s.superscript {
                    format!("^{}", s.text)
                } else {
                    s.text.clone()
                }
            })
            .collect()
    }

    /// Estimated width in pixels at the given font size.
    pub(crate) fn width(&self, size: f64) -> f64 {
        self.spans
            .iter()
            .map(|s| {
                let scale = if s.superscript {
                    SUPERSCRIPT_SCALE
                } else {
                    1.0
                };
                s.text.chars().count() as f64 * size * scale * AVERAGE_GLYPH_WIDTH
            })
            .sum()
    }
}

impl From<&str> for RichText {
    fn from(text: &str) -> Self {
        Self::plain(text)
    }
}

impl From<String> for RichText {
    fn from(text: String) -> Self {
        Self::plain(text)
    }
}

const SUPERSCRIPT_SCALE: f64 = 0.7;

/// System fonts, loaded once: loading them takes a while.
pub(crate) fn system_fonts() -> Arc<usvg::fontdb::Database> {
    static FONTS: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
    FONTS
        .get_or_init(|| {
            let mut db = usvg::fontdb::Database::new();
            db.load_system_fonts();
            Arc::new(db)
        })
        .clone()
}

/// Width of plain text at the font size `size`, in the same unit, laid out
/// with the system fonts as it will be drawn. Falls back to the estimate of
/// [`RichText::width`] when no font has the glyphs.
pub(crate) fn measure_width(text: &str, size: f64) -> f64 {
    let estimate = || RichText::plain(text).width(size);
    if text.trim().is_empty() {
        return estimate();
    }
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg"><text font-family="{FONT_FAMILY}" font-size="{size}">{}</text></svg>"#,
        escape(text)
    );
    let options = usvg::Options {
        fontdb: system_fonts(),
        ..Default::default()
    };
    match usvg::Tree::from_str(&svg, &options) {
        // NOTE: Text is laid out by font metrics, so the box spans the
        // advance widths of the glyphs
        Ok(tree) if tree.root().has_children() => tree.root().bounding_box().width() as f64,
        _ => estimate(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HAlign {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum VAlign {
    Top,
    Center,
    Bottom,
}

/// Font size and color of a piece of text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    /// Font size in points.
    pub fontsize: f64,
    pub color: Color,
    pub bold: bool,
}

impl TextStyle {
    pub fn new(fontsize: f64) -> Self {
        Self {
            fontsize,
            color: Color::BLACK,
            bold: false,
        }
    }
}

/// A title or axis label: its text and how it looks.
///
/// Returned by setters such as [`Axes::set_title`](crate::Axes::set_title),
/// to change its style.
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub text: RichText,
    pub style: TextStyle,
}

impl Label {
    pub(crate) fn new(text: impl Into<RichText>, fontsize: f64) -> Self {
        Self {
            text: text.into(),
            style: TextStyle::new(fontsize),
        }
    }

    /// Font size in points.
    pub fn fontsize(&mut self, size: f64) -> &mut Self {
        self.style.fontsize = size;
        self
    }

    pub fn color(&mut self, color: impl Into<Color>) -> &mut Self {
        self.style.color = color.into();
        self
    }

    pub fn bold(&mut self, bold: bool) -> &mut Self {
        self.style.bold = bold;
        self
    }
}

/// Where to put a piece of text, in pixels.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Placement {
    pub x: f64,
    pub y: f64,
    pub halign: HAlign,
    pub valign: VAlign,
    /// Counterclockwise rotation in degrees, around `(x, y)`.
    pub rotation: f64,
}

impl Placement {
    pub fn new(x: f64, y: f64, halign: HAlign, valign: VAlign) -> Self {
        Self {
            x,
            y,
            halign,
            valign,
            rotation: 0.0,
        }
    }

    pub fn rotated(self, rotation: f64) -> Self {
        Self { rotation, ..self }
    }
}

/// How far below the anchor point the baseline is, for text of `size` pixels.
pub(crate) fn baseline_offset(valign: VAlign, size: f64) -> f64 {
    // NOTE: Not every renderer supports `dominant-baseline`, so shift the
    // baseline by approximate font metrics instead
    match valign {
        VAlign::Top => 0.76 * size,
        VAlign::Center => 0.36 * size,
        VAlign::Bottom => -0.24 * size,
    }
}

/// Draw text. `size` is the font size in pixels.
pub(crate) fn draw(text: &RichText, size: f64, color: Color, bold: bool, at: Placement) -> SvgText {
    let anchor = match at.halign {
        HAlign::Left => "start",
        HAlign::Center => "middle",
        HAlign::Right => "end",
    };
    let dy = baseline_offset(at.valign, size);

    let mut element = SvgText::new("")
        .set("x", px(at.x))
        .set("y", px(at.y + dy))
        .set("font-family", FONT_FAMILY)
        .set("font-size", px(size))
        .set("text-anchor", anchor)
        .set("fill", color.to_hex_rgb());
    if color.a < 1.0 {
        element = element.set("fill-opacity", color.a);
    }
    if bold {
        element = element.set("font-weight", "bold");
    }
    if at.rotation != 0.0 {
        element = element.set(
            "transform",
            format!("rotate({} {} {})", px(-at.rotation), px(at.x), px(at.y)),
        );
    }
    // NOTE: The SVG writer puts each child node on its own line, and the
    // line breaks would show up as spaces between spans, so write the spans
    // as one piece of markup
    let markup: String = text
        .spans
        .iter()
        .map(|span| {
            let content = escape(&span.text);
            if span.superscript {
                format!(
                    r#"<tspan dy="{}" font-size="{}">{content}</tspan>"#,
                    px(-0.4 * size),
                    px(size * SUPERSCRIPT_SCALE)
                )
            } else {
                content
            }
        })
        .collect();
    element.add(Blob::new(markup))
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_superscript() {
        let text = RichText::power("10", "3");
        assert_eq!(text.to_plain_string(), "10^3");
        let svg = draw(
            &text,
            10.0,
            Color::BLACK,
            false,
            Placement::new(0.0, 0.0, HAlign::Center, VAlign::Top),
        )
        .to_string();
        assert!(svg.contains(r#"10<tspan dy="-4" font-size="7">3</tspan>"#));
    }

    #[test]
    fn escapes_markup() {
        let at = Placement::new(0.0, 0.0, HAlign::Center, VAlign::Top);
        let svg = draw(&"a<b & c".into(), 10.0, Color::BLACK, false, at).to_string();
        assert!(svg.contains("a&lt;b &amp; c"));
    }

    #[test]
    fn estimates_width() {
        assert_eq!(RichText::plain("abcd").width(10.0), 24.0);
    }
}
