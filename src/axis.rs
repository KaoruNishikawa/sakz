//! One axis of an [`Axes`](crate::Axes): its limits, scale, ticks and label.

use std::str::FromStr;

use svg::node::element::{Group, Line};

use crate::artists::px;
use crate::error::{Error, Result};
use crate::style::{Color, LineStyle};
use crate::text::{self, HAlign, Label, Placement, RichText, VAlign};
use crate::ticks::{self, Ticks};
use crate::transform::{Interval, Scale, Transform};

/// Which way tick marks point, relative to the plotting area.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TickDirection {
    #[default]
    Out,
    In,
    InOut,
}

/// Appearance of ticks and tick labels. Lengths are in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TickParams {
    pub direction: TickDirection,
    pub major_length: f64,
    pub minor_length: f64,
    pub major_width: f64,
    pub minor_width: f64,
    /// Gap between the tick marks and their labels.
    pub pad: f64,
    pub color: Color,
    /// Font size of tick labels.
    pub labelsize: f64,
    pub labelcolor: Color,
    /// Counterclockwise rotation of tick labels, in degrees.
    pub labelrotation: f64,
}

impl Default for TickParams {
    fn default() -> Self {
        Self {
            direction: TickDirection::Out,
            major_length: 3.5,
            minor_length: 2.0,
            major_width: 0.8,
            minor_width: 0.6,
            pad: 3.5,
            color: Color::BLACK,
            labelsize: 10.0,
            labelcolor: Color::BLACK,
            labelrotation: 0.0,
        }
    }
}

/// One of the axes of an [`Axes`](crate::Axes), as given to
/// [`Axes::axis`](crate::Axes::axis).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AxisName {
    X,
    Y,
    /// The vertical axis of 3D axes.
    Z,
}

impl AxisName {
    pub const ALL: [AxisName; 3] = [AxisName::X, AxisName::Y, AxisName::Z];

    pub(crate) fn index(self) -> usize {
        self as usize
    }
}

impl FromStr for AxisName {
    type Err = Error;

    /// Parse `"x"`, `"y"` or `"z"`.
    fn from_str(s: &str) -> Result<Self> {
        match s {
            "x" => Ok(AxisName::X),
            "y" => Ok(AxisName::Y),
            "z" => Ok(AxisName::Z),
            _ => Err(Error::InvalidArgument(format!(
                "'{s}' is not an axis; use 'x', 'y' or 'z'"
            ))),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Orientation {
    X,
    Y,
}

/// The x, y or z axis of an [`Axes`](crate::Axes).
#[derive(Clone, Debug, PartialEq)]
pub struct Axis {
    pub(crate) lim: (Option<f64>, Option<f64>),
    pub(crate) scale: Scale,
    pub(crate) margin: f64,
    label: Option<Label>,
    labelpad: f64,
    ticks: Option<Vec<f64>>,
    ticklabels: Option<Vec<String>>,
    categories: Vec<String>,
    minor_ticks: Option<bool>,
    tick_params: TickParams,
    grid: Option<LineStyle>,
    visible: bool,
}

impl Default for Axis {
    fn default() -> Self {
        Self {
            lim: (None, None),
            scale: Scale::Linear,
            margin: 0.05,
            label: None,
            labelpad: 4.0,
            ticks: None,
            ticklabels: None,
            categories: Vec::new(),
            minor_ticks: None,
            tick_params: TickParams::default(),
            grid: None,
            visible: true,
        }
    }
}

impl Axis {
    /// View limits. Give `None` for a bound to keep it autoscaled, and
    /// `min > max` to invert the axis.
    pub fn set_lim(
        &mut self,
        min: impl Into<Option<f64>>,
        max: impl Into<Option<f64>>,
    ) -> &mut Self {
        self.lim = (min.into(), max.into());
        self
    }

    pub fn set_scale(&mut self, scale: Scale) -> &mut Self {
        self.scale = scale;
        self
    }

    /// Padding added around the data when autoscaling, as a fraction of the
    /// data range. Default `0.05`.
    pub fn set_margin(&mut self, margin: f64) -> &mut Self {
        self.margin = margin;
        self
    }

    /// The axis label, returned to change its style.
    pub fn set_label(&mut self, text: impl Into<RichText>) -> &mut Label {
        let fontsize = self.tick_params.labelsize;
        self.label.insert(Label::new(text, fontsize))
    }

    /// Gap between the tick labels and the axis label, in points. Default `4`.
    pub fn set_labelpad(&mut self, pad: f64) -> &mut Self {
        self.labelpad = pad;
        self
    }

    /// Put major ticks at these positions instead of choosing them.
    pub fn set_ticks(&mut self, values: impl Into<Vec<f64>>) -> &mut Self {
        self.ticks = Some(values.into());
        self
    }

    /// Label the ticks set by [`Axis::set_ticks`] with these, in order.
    pub fn set_ticklabels<S: Into<String>>(
        &mut self,
        labels: impl IntoIterator<Item = S>,
    ) -> &mut Self {
        self.ticklabels = Some(labels.into_iter().map(Into::into).collect());
        self
    }

    /// The positions of named categories on this axis: `0`, `1`, `2`, ... in
    /// the order the names were first given. Names not yet on the axis are
    /// added after the others. Unless ticks are set with [`Axis::set_ticks`],
    /// the axis then shows a tick for each category, labeled with its name.
    ///
    /// ```
    /// let mut ax = sakz::Axes::new();
    /// let x = ax.axis(sakz::AxisName::X).category_positions(["apple", "banana"]);
    /// assert_eq!(x, [0.0, 1.0]);
    /// ax.bar(x, vec![3.0, 5.0]);
    /// ```
    pub fn category_positions<S: AsRef<str>>(
        &mut self,
        names: impl IntoIterator<Item = S>,
    ) -> Vec<f64> {
        names
            .into_iter()
            .map(|name| {
                let name = name.as_ref();
                let index = match self.categories.iter().position(|c| c == name) {
                    Some(index) => index,
                    None => {
                        self.categories.push(name.to_owned());
                        self.categories.len() - 1
                    }
                };
                index as f64
            })
            .collect()
    }

    /// Show or hide minor ticks. By default they are shown on log axes only.
    pub fn set_minor_ticks(&mut self, visible: bool) -> &mut Self {
        self.minor_ticks = Some(visible);
        self
    }

    pub fn tick_params(&mut self) -> &mut TickParams {
        &mut self.tick_params
    }

    pub(crate) fn label(&self) -> Option<&Label> {
        self.label.as_ref()
    }

    pub(crate) fn style(&self) -> &TickParams {
        &self.tick_params
    }

    pub(crate) fn is_visible(&self) -> bool {
        self.visible
    }

    /// Show grid lines at the major ticks, in matplotlib's default style.
    pub fn grid(&mut self, visible: bool) -> &mut Self {
        self.grid = visible.then(|| LineStyle::new(Color::from_hex(0xb0b0b0), 0.8));
        self
    }

    /// Show grid lines at the major ticks, in the given style.
    pub fn set_grid_style(&mut self, style: LineStyle) -> &mut Self {
        self.grid = Some(style);
        self
    }

    /// Show or hide the ticks, tick labels and axis label.
    pub fn set_visible(&mut self, visible: bool) -> &mut Self {
        self.visible = visible;
        self
    }

    pub(crate) fn ticks(
        &self,
        lim: Interval,
        length_px: f64,
        dpi: f64,
        orientation: Orientation,
    ) -> Ticks {
        let mut ticks = match &self.ticks {
            Some(values) => ticks::fixed(values, self.ticklabels.as_deref(), lim),
            None if !self.categories.is_empty() => {
                let positions: Vec<f64> = (0..self.categories.len()).map(|i| i as f64).collect();
                ticks::fixed(&positions, Some(&self.categories), lim)
            }
            None => {
                // NOTE: Same density as matplotlib: labels need about three
                // font sizes of room along x, and two along y
                let length_pt = length_px * 72.0 / dpi;
                let room = match orientation {
                    Orientation::X => 3.0,
                    Orientation::Y => 2.0,
                };
                let nbins = (length_pt / (self.tick_params.labelsize * room)).floor() as usize;
                ticks::auto(lim, self.scale, nbins.clamp(1, 9))
            }
        };
        if !self.minor_ticks.unwrap_or(self.scale == Scale::Log) {
            ticks.minor.clear();
        }
        ticks
    }

    /// Draw the grid lines, to go under the artists.
    pub(crate) fn render_grid(&self, orientation: Orientation, t: &Transform, dpi: f64) -> Group {
        let mut group = Group::new();
        let Some(style) = self.grid else {
            return group;
        };
        let lim = match orientation {
            Orientation::X => t.xlim,
            Orientation::Y => t.ylim,
        };
        let length = along(orientation, t);
        let width = style.width * dpi / 72.0;
        group = group
            .set("stroke", style.color.to_hex_rgb())
            .set("stroke-opacity", style.color.a)
            .set("stroke-width", px(width));
        if let Some(dash) = style.dash.dasharray(width) {
            group = group.set("stroke-dasharray", dash);
        }
        for (value, _) in self.ticks(lim, length, dpi, orientation).major {
            let line = match orientation {
                Orientation::X => {
                    let x = px(t.x(value));
                    Line::new()
                        .set("x1", x)
                        .set("x2", x)
                        .set("y1", px(t.rect.y))
                        .set("y2", px(t.rect.bottom()))
                }
                Orientation::Y => {
                    let y = px(t.y(value));
                    Line::new()
                        .set("y1", y)
                        .set("y2", y)
                        .set("x1", px(t.rect.x))
                        .set("x2", px(t.rect.right()))
                }
            };
            group = group.add(line);
        }
        group
    }

    /// Draw the ticks, their labels and the axis label, outside the plotting area.
    pub(crate) fn render(&self, orientation: Orientation, t: &Transform, dpi: f64) -> Group {
        let mut group = Group::new();
        if !self.visible {
            return group;
        }
        let to_px = |pt: f64| pt * dpi / 72.0;
        let p = &self.tick_params;
        let lim = match orientation {
            Orientation::X => t.xlim,
            Orientation::Y => t.ylim,
        };
        let ticks = self.ticks(lim, along(orientation, t), dpi, orientation);

        // NOTE: Distance from the edge of the plotting area, growing outward
        let (outward, inward) = match p.direction {
            TickDirection::Out => (1.0, 0.0),
            TickDirection::In => (0.0, 1.0),
            TickDirection::InOut => (0.5, 0.5),
        };
        let marks = ticks
            .major
            .iter()
            .map(|(v, _)| (*v, p.major_length, p.major_width))
            .chain(
                ticks
                    .minor
                    .iter()
                    .map(|v| (*v, p.minor_length, p.minor_width)),
            );
        for (value, length, width) in marks {
            let (from, to) = (-inward * to_px(length), outward * to_px(length));
            let line = match orientation {
                Orientation::X => {
                    let x = px(t.x(value));
                    let y = t.rect.bottom();
                    Line::new()
                        .set("x1", x)
                        .set("x2", x)
                        .set("y1", px(y + from))
                        .set("y2", px(y + to))
                }
                Orientation::Y => {
                    let y = px(t.y(value));
                    let x = t.rect.x;
                    Line::new()
                        .set("y1", y)
                        .set("y2", y)
                        .set("x1", px(x - from))
                        .set("x2", px(x - to))
                }
            };
            group = group.add(
                line.set("stroke", p.color.to_hex_rgb())
                    .set("stroke-width", px(to_px(width))),
            );
        }

        let labelsize = to_px(p.labelsize);
        let gap = outward * to_px(p.major_length) + to_px(p.pad);
        let mut extent = gap;
        for (value, label) in &ticks.major {
            let at = match orientation {
                Orientation::X => Placement::new(
                    t.x(*value),
                    t.rect.bottom() + gap,
                    HAlign::Center,
                    VAlign::Top,
                ),
                Orientation::Y => {
                    Placement::new(t.rect.x - gap, t.y(*value), HAlign::Right, VAlign::Center)
                }
            };
            let at = rotated_tick_label(at, p.labelrotation, orientation);
            group = group.add(text::draw(label, labelsize, p.labelcolor, false, at));
            extent = extent.max(gap + label_extent(label, labelsize, p.labelrotation, orientation));
        }

        if let Some(offset) = &ticks.offset {
            let at = match orientation {
                Orientation::X => Placement::new(
                    t.rect.right(),
                    t.rect.bottom() + extent,
                    HAlign::Right,
                    VAlign::Top,
                ),
                Orientation::Y => Placement::new(
                    t.rect.x,
                    t.rect.y - to_px(4.0),
                    HAlign::Left,
                    VAlign::Bottom,
                ),
            };
            group = group.add(text::draw(offset, labelsize, p.labelcolor, false, at));
            if orientation == Orientation::X {
                extent += 1.2 * labelsize;
            }
        }

        if let Some(label) = &self.label {
            let distance = extent + to_px(self.labelpad);
            let at = match orientation {
                Orientation::X => Placement::new(
                    t.rect.x + t.rect.width / 2.0,
                    t.rect.bottom() + distance,
                    HAlign::Center,
                    VAlign::Top,
                ),
                Orientation::Y => Placement::new(
                    t.rect.x - distance,
                    t.rect.y + t.rect.height / 2.0,
                    HAlign::Center,
                    VAlign::Bottom,
                )
                .rotated(90.0),
            };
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

/// Length of the axis in pixels.
fn along(orientation: Orientation, t: &Transform) -> f64 {
    match orientation {
        Orientation::X => t.rect.width,
        Orientation::Y => t.rect.height,
    }
}

/// Rotated x tick labels hang from their end, so that they don't overlap the axes.
fn rotated_tick_label(at: Placement, rotation: f64, orientation: Orientation) -> Placement {
    if rotation == 0.0 || orientation == Orientation::Y {
        return at.rotated(rotation);
    }
    let halign = if rotation > 0.0 {
        HAlign::Right
    } else {
        HAlign::Left
    };
    Placement {
        halign,
        valign: VAlign::Center,
        ..at
    }
    .rotated(rotation)
}

/// How far a tick label reaches away from the axis, in pixels.
fn label_extent(label: &RichText, size: f64, rotation: f64, orientation: Orientation) -> f64 {
    let (width, height) = (label.width(size), 1.2 * size);
    let (sin, cos) = rotation.to_radians().sin_cos();
    match orientation {
        Orientation::X => width * sin.abs() + height * cos.abs(),
        Orientation::Y => width * cos.abs() + height * sin.abs(),
    }
}
