//! Text: titles, axis labels and tick labels, with math between dollar signs.

use std::sync::{Arc, OnceLock};

use svg::node::element::{Element, Group, Text as SvgText, SVG};
use svg::node::Blob;

use crate::artists::px;
use crate::error::Result;
use crate::math::{self, MathImage};
use crate::style::Color;

/// Fonts to try, in order: the serif fonts matplotlib tries first, then
/// common ones, then the system's serif font.
pub(crate) const FONT_FAMILY: &str =
    "DejaVu Serif, Bitstream Vera Serif, Times New Roman, Times, Liberation Serif, serif";

/// Width of an average glyph, as a fraction of the font size. Text is not
/// measured, so layout that depends on text width uses this estimate.
const AVERAGE_GLYPH_WIDTH: f64 = 0.6;

/// Text with optional superscripts, such as `10⁻³`, or with math between
/// dollar signs, such as `"speed $v$ [m/s]"`.
///
/// Text with math is typeset whole, as matplotlib's mathtext does: an even,
/// nonzero number of `$` makes it math, and `\$` is a dollar sign.
#[derive(Clone, Debug, PartialEq)]
pub struct RichText {
    content: Content,
}

#[derive(Clone, Debug, PartialEq)]
enum Content {
    Spans(Vec<Span>),
    /// The text as written, with its dollar signs.
    Math(String),
}

impl Default for RichText {
    fn default() -> Self {
        Self {
            content: Content::Spans(Vec::new()),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Span {
    text: String,
    superscript: bool,
}

impl RichText {
    /// Text shown as it is, dollar signs included.
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            content: Content::Spans(vec![Span {
                text: text.into(),
                superscript: false,
            }]),
        }
    }

    /// Text with math between dollar signs, or an error if the math cannot
    /// be typeset, such as `"$\\frac{1}$"`. Text without math is plain.
    pub fn parse(text: impl Into<String>) -> Result<Self> {
        let text = text.into();
        match math::to_latex(&text, false) {
            Some(latex) => {
                math::typeset(&latex, 10.0, Color::BLACK)?;
                Ok(Self {
                    content: Content::Math(text),
                })
            }
            None => Ok(Self::plain(text)),
        }
    }

    /// Text with math between dollar signs, as [`RichText::parse`], but
    /// shown as plain text if the math cannot be typeset. Strings convert
    /// to rich text with this.
    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        Self::parse(text.as_str()).unwrap_or_else(|_| Self::plain(text))
    }

    /// `base` raised to `exponent`, like `10²`.
    pub fn power(base: impl Into<String>, exponent: impl Into<String>) -> Self {
        Self {
            content: Content::Spans(vec![
                Span {
                    text: base.into(),
                    superscript: false,
                },
                Span {
                    text: exponent.into(),
                    superscript: true,
                },
            ]),
        }
    }

    pub fn is_empty(&self) -> bool {
        match &self.content {
            Content::Spans(spans) => spans.iter().all(|s| s.text.is_empty()),
            Content::Math(source) => source.is_empty(),
        }
    }

    /// Whether the text has math, typeset as LaTeX.
    pub fn is_math(&self) -> bool {
        matches!(self.content, Content::Math(_))
    }

    /// The text without formatting, such as `10^-3`, or with math, as written.
    pub fn to_plain_string(&self) -> String {
        match &self.content {
            Content::Spans(spans) => spans
                .iter()
                .map(|s| {
                    if s.superscript {
                        format!("^{}", s.text)
                    } else {
                        s.text.clone()
                    }
                })
                .collect(),
            Content::Math(source) => source.clone(),
        }
    }

    /// Width in pixels at the given font size: of math as typeset, and of
    /// other text estimated.
    pub(crate) fn width(&self, size: f64) -> f64 {
        match &self.content {
            Content::Spans(spans) => spans
                .iter()
                .map(|s| {
                    let scale = if s.superscript {
                        SUPERSCRIPT_SCALE
                    } else {
                        1.0
                    };
                    s.text.chars().count() as f64 * size * scale * AVERAGE_GLYPH_WIDTH
                })
                .sum(),
            Content::Math(_) => self
                .typeset(size, Color::BLACK, false)
                .map_or(0.0, |image| image.width),
        }
    }

    /// The math typeset at `size` pixels, or `None` for text without math.
    pub(crate) fn typeset(&self, size: f64, color: Color, bold: bool) -> Option<MathImage> {
        let Content::Math(source) = &self.content else {
            return None;
        };
        // NOTE: Math was checked when the text was made
        math::to_latex(source, bold).and_then(|latex| math::typeset(&latex, size, color).ok())
    }
}

impl From<&str> for RichText {
    fn from(text: &str) -> Self {
        Self::new(text)
    }
}

impl From<String> for RichText {
    fn from(text: String) -> Self {
        Self::new(text)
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
pub(crate) enum HorizontalAlignment {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum VerticalAlignment {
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
    pub horizontal_alignment: HorizontalAlignment,
    pub vertical_alignment: VerticalAlignment,
    /// Counterclockwise rotation in degrees, around `(x, y)`.
    pub rotation: f64,
}

impl Placement {
    pub fn new(
        x: f64,
        y: f64,
        horizontal_alignment: HorizontalAlignment,
        vertical_alignment: VerticalAlignment,
    ) -> Self {
        Self {
            x,
            y,
            horizontal_alignment,
            vertical_alignment,
            rotation: 0.0,
        }
    }

    pub fn rotated(self, rotation: f64) -> Self {
        Self { rotation, ..self }
    }
}

/// How far below the anchor point the baseline is, for text of `size` pixels.
pub(crate) fn baseline_offset(vertical_alignment: VerticalAlignment, size: f64) -> f64 {
    // NOTE: Not every renderer supports `dominant-baseline`, so shift the
    // baseline by approximate font metrics instead
    match vertical_alignment {
        VerticalAlignment::Top => 0.76 * size,
        VerticalAlignment::Center => 0.36 * size,
        VerticalAlignment::Bottom => -0.24 * size,
    }
}

/// Draw text. `size` is the font size in pixels.
///
/// Plain text is an SVG `text` element, and math a nested `svg` element of
/// glyph outlines; both are placed by their `x` and `y`, which are
/// [`position_offset`] away from the placement.
pub(crate) fn draw(text: &RichText, size: f64, color: Color, bold: bool, at: Placement) -> Element {
    match text.typeset(size, color, bold) {
        Some(image) => draw_math(&image, color, at),
        None => draw_spans(text, size, color, bold, at).into(),
    }
}

/// How far the `x` and `y` of the element [`draw`] makes are from where the
/// text is placed.
pub(crate) fn position_offset(text: &RichText, size: f64, bold: bool, at: Placement) -> (f64, f64) {
    match text.typeset(size, Color::BLACK, bold) {
        Some(image) => math_offset(&image, at),
        None => (0.0, baseline_offset(at.vertical_alignment, size)),
    }
}

/// From the placement to the top left corner of the math.
fn math_offset(image: &MathImage, at: Placement) -> (f64, f64) {
    let dx = match at.horizontal_alignment {
        HorizontalAlignment::Left => 0.0,
        HorizontalAlignment::Center => -image.width / 2.0,
        HorizontalAlignment::Right => -image.width,
    };
    let dy = match at.vertical_alignment {
        VerticalAlignment::Top => 0.0,
        VerticalAlignment::Center => -image.height / 2.0,
        VerticalAlignment::Bottom => -image.height,
    };
    (dx, dy)
}

fn draw_math(image: &MathImage, color: Color, at: Placement) -> Element {
    let (dx, dy) = math_offset(image, at);
    let mut element = SVG::new()
        .set("x", px(at.x + dx))
        .set("y", px(at.y + dy))
        .set("width", px(image.width))
        .set("height", px(image.height))
        .set("viewBox", image.view_box.as_str())
        .set("overflow", "visible");
    if color.a < 1.0 {
        element = element.set("fill-opacity", color.a);
    }
    let element = element.add(Blob::new(image.body.as_str()));
    if at.rotation == 0.0 {
        return element.into();
    }
    Group::new()
        .set(
            "transform",
            format!("rotate({} {} {})", px(-at.rotation), px(at.x), px(at.y)),
        )
        .add(element)
        .into()
}

fn draw_spans(text: &RichText, size: f64, color: Color, bold: bool, at: Placement) -> SvgText {
    // NOTE: Math that cannot be typeset at this size shows as written
    let source;
    let spans = match &text.content {
        Content::Spans(spans) => spans.as_slice(),
        Content::Math(text) => {
            source = [Span {
                text: text.clone(),
                superscript: false,
            }];
            &source
        }
    };
    let anchor = match at.horizontal_alignment {
        HorizontalAlignment::Left => "start",
        HorizontalAlignment::Center => "middle",
        HorizontalAlignment::Right => "end",
    };
    let dy = baseline_offset(at.vertical_alignment, size);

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
    let markup: String = spans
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
            Placement::new(
                0.0,
                0.0,
                HorizontalAlignment::Center,
                VerticalAlignment::Top,
            ),
        )
        .to_string();
        assert!(svg.contains(r#"10<tspan dy="-4" font-size="7">3</tspan>"#));
    }

    #[test]
    fn escapes_markup() {
        let at = Placement::new(
            0.0,
            0.0,
            HorizontalAlignment::Center,
            VerticalAlignment::Top,
        );
        let svg = draw(&"a<b & c".into(), 10.0, Color::BLACK, false, at).to_string();
        assert!(svg.contains("a&lt;b &amp; c"));
    }

    #[test]
    fn reads_math_between_dollars() {
        assert!(RichText::new("speed $v$").is_math());
        assert!(!RichText::new("costs $5").is_math());
        assert!(!RichText::plain("$v$").is_math());
        assert!(RichText::parse(r"$\frac{1}$").is_err());
        // NOTE: Strings convert leniently, showing invalid math as written
        let invalid = RichText::from(r"$\frac{1}$");
        assert!(!invalid.is_math());
        assert_eq!(invalid.to_plain_string(), r"$\frac{1}$");
    }

    #[test]
    fn draws_math_as_outlines_placed_by_its_box() {
        let text = RichText::new(r"$\alpha^2$");
        let image = text.typeset(20.0, Color::BLACK, false).unwrap();
        let at = Placement::new(
            100.0,
            50.0,
            HorizontalAlignment::Right,
            VerticalAlignment::Bottom,
        );
        let svg = draw(&text, 20.0, Color::BLACK, false, at).to_string();
        assert!(svg.starts_with("<svg") && svg.contains("<path"));
        assert!(svg.contains(&format!(r#"x="{}""#, px(100.0 - image.width))));
        assert!(svg.contains(&format!(r#"y="{}""#, px(50.0 - image.height))));
        assert_eq!(
            position_offset(&text, 20.0, false, at),
            (-image.width, -image.height)
        );
        assert!(text.width(20.0) > 0.0);

        let rotated = draw(&text, 20.0, Color::BLACK, false, at.rotated(90.0)).to_string();
        assert!(rotated.starts_with("<g transform=\"rotate(-90 100 50)\""));
    }

    #[test]
    fn estimates_width() {
        assert_eq!(RichText::plain("abcd").width(10.0), 24.0);
    }
}
