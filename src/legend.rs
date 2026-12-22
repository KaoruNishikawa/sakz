//! The legend: a box naming the labeled artists of an axes.

use std::str::FromStr;

use svg::node::element::{Group, Rectangle as SvgRectangle};

use crate::artists::{px, Artist, RenderContext};
use crate::error::{Error, Result};
use crate::style::Color;
use crate::text::{self, HorizontalAlignment, Placement, RichText, VerticalAlignment};
use crate::transform::Rectangle;

/// Where the legend goes inside the axes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LegendLocation {
    /// The corner or side that covers the fewest data points.
    #[default]
    Best,
    UpperRight,
    UpperLeft,
    LowerLeft,
    LowerRight,
    Right,
    CenterLeft,
    CenterRight,
    LowerCenter,
    UpperCenter,
    Center,
}

impl LegendLocation {
    /// Locations tried by [`LegendLocation::Best`], in order of preference.
    const CANDIDATES: [LegendLocation; 10] = [
        LegendLocation::UpperRight,
        LegendLocation::UpperLeft,
        LegendLocation::LowerLeft,
        LegendLocation::LowerRight,
        LegendLocation::Right,
        LegendLocation::CenterLeft,
        LegendLocation::CenterRight,
        LegendLocation::LowerCenter,
        LegendLocation::UpperCenter,
        LegendLocation::Center,
    ];

    /// Position of a `width` x `height` box at this location, `pad` pixels
    /// away from the edges of `area`.
    fn place(&self, area: Rectangle, width: f64, height: f64, pad: f64) -> Rectangle {
        let left = area.x + pad;
        let right = area.right() - pad - width;
        let center_x = area.x + (area.width - width) / 2.0;
        let top = area.y + pad;
        let bottom = area.bottom() - pad - height;
        let center_y = area.y + (area.height - height) / 2.0;
        let (x, y) = match self {
            LegendLocation::Best | LegendLocation::UpperRight => (right, top),
            LegendLocation::UpperLeft => (left, top),
            LegendLocation::LowerLeft => (left, bottom),
            LegendLocation::LowerRight => (right, bottom),
            LegendLocation::Right | LegendLocation::CenterRight => (right, center_y),
            LegendLocation::CenterLeft => (left, center_y),
            LegendLocation::LowerCenter => (center_x, bottom),
            LegendLocation::UpperCenter => (center_x, top),
            LegendLocation::Center => (center_x, center_y),
        };
        Rectangle::new(x, y, width, height)
    }
}

impl FromStr for LegendLocation {
    type Err = Error;

    /// Parse a matplotlib location name, such as `"upper right"`.
    fn from_str(s: &str) -> Result<Self> {
        Ok(match s {
            "best" => LegendLocation::Best,
            "upper right" => LegendLocation::UpperRight,
            "upper left" => LegendLocation::UpperLeft,
            "lower left" => LegendLocation::LowerLeft,
            "lower right" => LegendLocation::LowerRight,
            "right" => LegendLocation::Right,
            "center left" => LegendLocation::CenterLeft,
            "center right" => LegendLocation::CenterRight,
            "lower center" => LegendLocation::LowerCenter,
            "upper center" => LegendLocation::UpperCenter,
            "center" => LegendLocation::Center,
            _ => {
                return Err(Error::InvalidArgument(format!(
                    "'{s}' is not a valid legend location"
                )))
            }
        })
    }
}

/// Spacing of the legend, in units of its font size, as in matplotlib.
const BORDER_PAD: f64 = 0.4;
const LABEL_SPACING: f64 = 0.5;
const HANDLE_LENGTH: f64 = 2.0;
const HANDLE_TEXT_PAD: f64 = 0.8;
const BORDER_AXES_PAD: f64 = 0.5;
const COLUMN_SPACING: f64 = 2.0;

/// A legend, created by [`Axes::legend`](crate::Axes::legend).
#[derive(Clone, Debug, PartialEq)]
pub struct Legend {
    location: LegendLocation,
    frame: bool,
    title: Option<String>,
    fontsize: f64,
    columns: usize,
}

impl Default for Legend {
    fn default() -> Self {
        Self {
            location: LegendLocation::Best,
            frame: true,
            title: None,
            fontsize: 10.0,
            columns: 1,
        }
    }
}

impl Legend {
    pub fn location(&mut self, location: LegendLocation) -> &mut Self {
        self.location = location;
        self
    }

    /// Whether to draw the box behind the legend.
    pub fn frame(&mut self, frame: bool) -> &mut Self {
        self.frame = frame;
        self
    }

    pub fn title(&mut self, title: impl Into<String>) -> &mut Self {
        self.title = Some(title.into());
        self
    }

    /// Font size in points.
    pub fn fontsize(&mut self, size: f64) -> &mut Self {
        self.fontsize = size;
        self
    }

    /// Number of columns the entries are spread over.
    pub fn columns(&mut self, columns: usize) -> &mut Self {
        self.columns = columns.max(1);
        self
    }

    /// Draw the legend for the labeled `artists`. `occupied` are the pixel
    /// positions of data points, which [`LegendLocation::Best`] tries to avoid.
    pub(crate) fn render(
        &self,
        artists: &[&dyn Artist],
        ctx: &RenderContext,
        occupied: &[(f64, f64)],
    ) -> Group {
        let entries: Vec<(&dyn Artist, RichText)> = artists
            .iter()
            .filter_map(|a| a.label().map(|l| (*a, RichText::new(l))))
            .collect();
        let mut group = Group::new();
        if entries.is_empty() {
            return group;
        }

        let size = ctx.points_to_pixels(self.fontsize);
        let em = |n: f64| n * size;
        let rows = entries.len().div_ceil(self.columns);
        let columns = entries.len().div_ceil(rows);
        let row_pitch = em(1.0 + LABEL_SPACING);
        let title = self.title.as_ref().map(|t| RichText::new(t.as_str()));
        let title_height = if title.is_some() { row_pitch } else { 0.0 };

        // NOTE: Entries fill each column from the top before the next column
        let column_widths: Vec<f64> = entries
            .chunks(rows)
            .map(|col| {
                let label_width = col.iter().map(|(_, l)| l.width(size)).fold(0.0, f64::max);
                em(HANDLE_LENGTH + HANDLE_TEXT_PAD) + label_width
            })
            .collect();
        let content_width =
            column_widths.iter().sum::<f64>() + em(COLUMN_SPACING) * (columns - 1) as f64;
        let title_width = title.as_ref().map_or(0.0, |t| t.width(size));
        let width = content_width.max(title_width) + 2.0 * em(BORDER_PAD);
        let height =
            title_height + rows as f64 * row_pitch - em(LABEL_SPACING) + 2.0 * em(BORDER_PAD);

        let area = ctx.transform.rectangle;
        let pad = em(BORDER_AXES_PAD);
        let frame = match self.location {
            LegendLocation::Best => LegendLocation::CANDIDATES
                .iter()
                .map(|location| location.place(area, width, height, pad))
                .min_by_key(|r| occupied.iter().filter(|(x, y)| r.contains(*x, *y)).count())
                .expect("there are candidates"),
            location => location.place(area, width, height, pad),
        };

        if self.frame {
            group = group.add(
                SvgRectangle::new()
                    .set("x", px(frame.x))
                    .set("y", px(frame.y))
                    .set("width", px(width))
                    .set("height", px(height))
                    .set("rx", px(em(0.2)))
                    .set("fill", "#ffffff")
                    .set("fill-opacity", 0.8)
                    .set("stroke", "#cccccc")
                    .set("stroke-width", px(ctx.points_to_pixels(1.0))),
            );
        }

        let inner_x = frame.x + em(BORDER_PAD);
        let mut y = frame.y + em(BORDER_PAD);
        if let Some(title) = &title {
            let at = Placement::new(
                frame.x + width / 2.0,
                y,
                HorizontalAlignment::Center,
                VerticalAlignment::Top,
            );
            group = group.add(text::draw(title, size, Color::BLACK, false, at));
            y += title_height;
        }

        let mut column_x = inner_x;
        for (column, width) in entries.chunks(rows).zip(&column_widths) {
            for (row, (artist, label)) in column.iter().enumerate() {
                let center_y = y + row as f64 * row_pitch + em(0.5);
                let handle_center = (column_x + em(HANDLE_LENGTH) / 2.0, center_y);
                if let Some(handle) = artist.legend_handle(ctx, handle_center, em(HANDLE_LENGTH)) {
                    group = group.add(handle);
                }
                let at = Placement::new(
                    column_x + em(HANDLE_LENGTH + HANDLE_TEXT_PAD),
                    center_y,
                    HorizontalAlignment::Left,
                    VerticalAlignment::Center,
                );
                group = group.add(text::draw(label, size, Color::BLACK, false, at));
            }
            column_x += width + em(COLUMN_SPACING);
        }
        group
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_locations() {
        assert_eq!(
            "lower left".parse::<LegendLocation>().unwrap(),
            LegendLocation::LowerLeft
        );
        assert!("top".parse::<LegendLocation>().is_err());
    }

    #[test]
    fn places_inside_area() {
        let area = Rectangle::new(0.0, 0.0, 100.0, 50.0);
        let r = LegendLocation::LowerRight.place(area, 20.0, 10.0, 5.0);
        assert_eq!((r.x, r.y), (75.0, 35.0));
    }
}
