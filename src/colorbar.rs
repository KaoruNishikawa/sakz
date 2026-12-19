//! The colorbar: the scale of the colors an artist maps its values to.

use svg::node::element::{Definitions, Group, Line, LinearGradient, Rectangle, Stop};

use crate::artists::px;
use crate::style::ColorMapping;
use crate::text::{self, HAlign, Label, Placement, RichText, VAlign};
use crate::ticks;
use crate::transform::Rect;

/// Share of the axes width taken by the colorbar and the gap before it, as
/// in matplotlib.
pub(crate) const FRACTION: f64 = 0.15;
pub(crate) const PAD: f64 = 0.05;
/// Height of the bar over its width.
const ASPECT: f64 = 20.0;
/// Colors sampled from the colormap for the gradient.
const STOPS: usize = 64;

/// A colorbar beside an axes, created by [`Axes::colorbar`](crate::Axes::colorbar).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Colorbar {
    label: Option<Label>,
    artist: Option<usize>,
}

impl Colorbar {
    /// The label beside the bar, returned to change its style.
    pub fn set_label(&mut self, text: impl Into<RichText>) -> &mut Label {
        self.label.insert(Label::new(text, 10.0))
    }

    /// Show the colors of the `index`-th artist of the axes. By default the
    /// last artist that maps values to colors is shown.
    pub fn set_artist(&mut self, index: usize) -> &mut Self {
        self.artist = Some(index);
        self
    }

    pub(crate) fn artist(&self) -> Option<usize> {
        self.artist
    }

    /// The bar's rectangle, to the right of the axes area `axes`.
    pub(crate) fn place(axes: Rect, full_width: f64) -> Rect {
        let width = axes.height / ASPECT;
        Rect::new(axes.right() + PAD * full_width, axes.y, width, axes.height)
    }

    pub(crate) fn render(&self, mapping: &ColorMapping, bar: Rect, dpi: f64, id: &str) -> Group {
        let to_px = |pt: f64| pt * dpi / 72.0;
        let gradient_id = format!("{id}-gradient");

        // NOTE: Stops are evenly spaced in the norm's space, as the bar is
        let mut gradient = LinearGradient::new()
            .set("id", gradient_id.clone())
            .set("x1", 0)
            .set("y1", 1)
            .set("x2", 0)
            .set("y2", 0);
        for i in 0..=STOPS {
            let t = i as f64 / STOPS as f64;
            gradient = gradient.add(
                Stop::new()
                    .set("offset", t)
                    .set("stop-color", mapping.cmap.at(t).to_hex_rgb()),
            );
        }

        let rect = |r: Rect| {
            Rectangle::new()
                .set("x", px(r.x))
                .set("y", px(r.y))
                .set("width", px(r.width))
                .set("height", px(r.height))
        };
        let mut group = Group::new()
            .add(Definitions::new().add(gradient))
            .add(rect(bar).set("fill", format!("url(#{gradient_id})")))
            .add(
                rect(bar)
                    .set("fill", "none")
                    .set("stroke", "black")
                    .set("stroke-width", px(to_px(0.8))),
            );

        let scale = mapping.norm.scale();
        let (lo, hi) = (
            scale.forward(mapping.range.0),
            scale.forward(mapping.range.1),
        );
        let y_of = |v: f64| bar.bottom() - (scale.forward(v) - lo) / (hi - lo) * bar.height;

        let length_pt = bar.height * 72.0 / dpi;
        let nbins = ((length_pt / 20.0).floor() as usize).clamp(1, 9);
        let ticks = ticks::auto(mapping.range, scale, nbins);
        let (tick_length, labelsize) = (to_px(3.5), to_px(10.0));
        let label_x = bar.right() + tick_length + to_px(3.5);
        let mut extent: f64 = 0.0;
        for (value, label) in &ticks.major {
            let y = px(y_of(*value));
            group = group.add(
                Line::new()
                    .set("x1", px(bar.right()))
                    .set("x2", px(bar.right() + tick_length))
                    .set("y1", y)
                    .set("y2", y)
                    .set("stroke", "black")
                    .set("stroke-width", px(to_px(0.8))),
            );
            let at = Placement::new(label_x, y, HAlign::Left, VAlign::Center);
            group = group.add(text::draw(label, labelsize, crate::Color::BLACK, false, at));
            extent = extent.max(label.width(labelsize));
        }
        if let Some(offset) = &ticks.offset {
            let at = Placement::new(bar.x, bar.y - to_px(4.0), HAlign::Left, VAlign::Bottom);
            group = group.add(text::draw(
                offset,
                labelsize,
                crate::Color::BLACK,
                false,
                at,
            ));
        }

        if let Some(label) = &self.label {
            let at = Placement::new(
                label_x + extent + to_px(4.0),
                bar.y + bar.height / 2.0,
                HAlign::Center,
                VAlign::Top,
            )
            .rotated(90.0);
            let style = label.style;
            group = group.add(text::draw(
                &label.text,
                to_px(style.fontsize),
                style.color,
                style.bold,
                at,
            ));
        }
        group
    }
}
