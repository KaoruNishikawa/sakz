//! Math in text, written between dollar signs as in matplotlib and LaTeX:
//! `"speed $v$ [m/s]"`.
//!
//! Text with math is typeset whole by [`latex_rust`], with the parts outside
//! the dollar signs as LaTeX text, and drawn as glyph outlines of the STIX
//! Two Math font, so that it looks the same in every output format.

use std::fmt::Write;

use latex_rust::{Dim, MathFont, MathStyle, SvgOptions};

use crate::error::{Error, Result};
use crate::style::Color;

/// The LaTeX source of `text`, if it has math: an even, nonzero number of
/// dollar signs not escaped as `\$`. The parts outside them become
/// `\text{...}`, or `\textbf{...}` when `bold`.
pub(crate) fn to_latex(text: &str, bold: bool) -> Option<String> {
    let dollars = unescaped_dollars(text);
    if dollars.is_empty() || dollars.len() % 2 == 1 {
        return None;
    }
    let command = if bold { r"\textbf" } else { r"\text" };
    let mut latex = String::new();
    let mut start = 0;
    for (i, &dollar) in dollars.iter().enumerate() {
        let piece = &text[start..dollar];
        if i % 2 == 0 {
            if !piece.is_empty() {
                write!(
                    latex,
                    "{command}{{{}}}",
                    escape_text(&piece.replace(r"\$", "$"))
                )
                .expect("writing to a String");
            }
        } else {
            // NOTE: Braces keep the math of each pair apart, as separate
            // `$...$` are in LaTeX
            write!(latex, "{{{piece}}}").expect("writing to a String");
        }
        start = dollar + 1;
    }
    let rest = &text[start..];
    if !rest.is_empty() {
        write!(
            latex,
            "{command}{{{}}}",
            escape_text(&rest.replace(r"\$", "$"))
        )
        .expect("writing to a String");
    }
    Some(latex)
}

/// Byte positions of the dollar signs that are not escaped with a backslash.
fn unescaped_dollars(text: &str) -> Vec<usize> {
    let mut positions = Vec::new();
    let mut escaped = false;
    for (i, c) in text.char_indices() {
        if c == '$' && !escaped {
            positions.push(i);
        }
        escaped = c == '\\' && !escaped;
    }
    positions
}

/// Text written so that LaTeX's text mode shows it as it is.
fn escape_text(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '{' | '}' | '$' | '%' | '&' | '#' | '_' => {
                escaped.push('\\');
                escaped.push(c);
            }
            // NOTE: An empty group ends the command, without eating a space
            '\\' => escaped.push_str(r"\textbackslash{}"),
            '^' => escaped.push_str(r"\textasciicircum{}"),
            '~' => escaped.push_str(r"\textasciitilde{}"),
            _ => escaped.push(c),
        }
    }
    escaped
}

/// Typeset math, in pixels.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MathImage {
    pub width: f64,
    pub height: f64,
    /// Distance from the top down to the baseline.
    pub baseline: f64,
    /// The `viewBox` of the artwork, and the artwork as SVG markup.
    pub view_box: String,
    pub body: String,
}

/// Typeset `latex` with an em of `size` pixels.
pub(crate) fn typeset(latex: &str, size: f64, color: Color) -> Result<MathImage> {
    let invalid =
        |e: latex_rust::Error| Error::InvalidArgument(format!("cannot typeset '{latex}': {e}"));
    let font = MathFont::stix_two_math().map_err(invalid)?;
    // NOTE: Sizes are exact rationals; hundredths of a pixel are plenty
    let em = Dim::ratio((size * 100.0).round() as i64, 100);
    let ast = latex_rust::parse(latex).map_err(|e| invalid(e.into()))?;
    let tree =
        latex_rust::layout_with_em_size_pt(&ast, &font, MathStyle::Text, &em).map_err(invalid)?;
    let options = SvgOptions {
        font_size_pt: em,
        color: latex_rust::Color::rgb(channel(color.r), channel(color.g), channel(color.b)),
        display: false,
    };
    let image = latex_rust::render_svg_with_metrics(&tree, &font, &options).map_err(invalid)?;
    let (view_box, body) = split_svg(&image.svg)
        .ok_or_else(|| Error::Render(format!("unexpected SVG from typesetting '{latex}'")))?;
    Ok(MathImage {
        width: to_f64(&image.width_pt),
        height: to_f64(&image.height_pt),
        baseline: to_f64(&image.baseline_pt),
        view_box,
        body,
    })
}

fn channel(value: f64) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn to_f64(dim: &Dim) -> f64 {
    match dim.as_ratio() {
        Some((num, den)) => num as f64 / den as f64,
        None => dim.to_dec_string().parse().unwrap_or(0.0),
    }
}

/// The `viewBox` and the content of a standalone SVG document.
fn split_svg(svg: &str) -> Option<(String, String)> {
    let open = svg.find("<svg")?;
    let tag_end = open + svg[open..].find('>')?;
    let tag = &svg[open..tag_end];
    let view_box = tag.split("viewBox=\"").nth(1)?.split('"').next()?;
    let body = &svg[tag_end + 1..svg.rfind("</svg>")?];
    Some((view_box.to_string(), body.trim().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_math_between_dollars() {
        assert_eq!(to_latex("plain", false), None);
        assert_eq!(to_latex("costs $5", false), None);
        assert_eq!(to_latex(r"\$5 and \$6", false), None);
        assert_eq!(to_latex("$x$", false).unwrap(), "{x}");
        assert_eq!(
            to_latex("speed $v$ [m/s]", false).unwrap(),
            r"\text{speed }{v}\text{ [m/s]}"
        );
        assert_eq!(to_latex("$a$$b$", false).unwrap(), "{a}{b}");
        assert_eq!(to_latex("$x$ y", true).unwrap(), r"{x}\textbf{ y}");
    }

    #[test]
    fn escapes_text_outside_math() {
        assert_eq!(
            to_latex(r"\$1 {50%} a_b ^~\ $x$", false).unwrap(),
            r"\text{\$1 \{50\%\} a\_b \textasciicircum{}\textasciitilde{}\textbackslash{} }{x}"
        );
    }

    #[test]
    fn keeps_escaped_dollars_in_math() {
        assert_eq!(to_latex(r"$\$x$", false).unwrap(), r"{\$x}");
    }

    #[test]
    fn typesets_in_pixels() {
        let small = typeset(r"\frac{1}{2}", 10.0, Color::BLACK).unwrap();
        let large = typeset(r"\frac{1}{2}", 20.0, Color::BLACK).unwrap();
        assert!((large.width / small.width - 2.0).abs() < 0.05);
        assert!(small.height > small.baseline && small.baseline > 0.0);
        assert!(small.body.contains("<path") && !small.body.contains("<svg"));
        assert_eq!(small.view_box.split(' ').count(), 4);
    }

    #[test]
    fn rejects_invalid_latex() {
        assert!(typeset(r"\frac{1}", 10.0, Color::BLACK).is_err());
        assert!(typeset(r"\nosuchcommand", 10.0, Color::BLACK).is_err());
    }
}
