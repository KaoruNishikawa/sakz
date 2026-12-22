//! A plotting area: a coordinate system and the artists drawn in it.

use std::any::Any;
use std::str::FromStr;

use svg::node::element::{ClipPath, Definitions, Group, Rectangle};

use crate::artists::{
    px, Artist, Bar, Bar3D, BarOrientation, Line, RenderContext, Scatter, Target,
};
use crate::axes3d;
use crate::axis::{Axis, Orientation};
use crate::colorbar::{self, Colorbar};
use crate::error::{Error, Result};
use crate::legend::Legend;
use crate::projection::{Projection3D, Rotation, View};
use crate::style::{Color, TAB10};
use crate::text::{self, HAlign, Label, Placement, RichText, VAlign};
use crate::transform::{DataLimits, Interval, Rect, Scale, Transform};

/// How the axes box relates data units on x to data units on y.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Aspect {
    /// Fill the space given to the axes.
    #[default]
    Auto,
    /// One unit on x is as long as one unit on y.
    Equal,
    /// One unit on y is this many times as long as one unit on x.
    Ratio(f64),
}

impl FromStr for Aspect {
    type Err = Error;

    /// Parse `"auto"`, `"equal"` or a number, as matplotlib's `set_aspect`.
    fn from_str(s: &str) -> Result<Self> {
        match s {
            "auto" => Ok(Aspect::Auto),
            "equal" => Ok(Aspect::Equal),
            _ => match s.parse::<f64>() {
                Ok(ratio) if ratio.is_finite() && ratio > 0.0 => Ok(Aspect::Ratio(ratio)),
                _ => Err(Error::InvalidArgument(format!(
                    "'{s}' is not a valid aspect; use 'auto', 'equal' or a positive number"
                ))),
            },
        }
    }
}

/// A plotting area inside a [`Figure`](crate::Figure).
///
/// Create plots with methods such as [`Axes::plot`] and [`Axes::scatter`], and configure the
/// coordinate system with the `set_*` methods, or in more detail through
/// [`Axes::xaxis`] and [`Axes::yaxis`].
///
/// Axes holding 3D data, such as from [`Axes::plot3d`] or [`Axes::scatter3d`],
/// are drawn in 3D, seen from [`Axes::view_init`], and turning in SVG output
/// unless [`Axes::set_rotation`] turns that off.
pub struct Axes {
    artists: Vec<Box<dyn Artist>>,
    xaxis: Axis,
    yaxis: Axis,
    zaxis: Axis,
    view: View,
    title: Option<Label>,
    legend: Option<Legend>,
    colorbar: Option<Colorbar>,
    aspect: Aspect,
    facecolor: Color,
    frame_on: bool,
    color_cycle: usize,
}

impl Default for Axes {
    fn default() -> Self {
        Self {
            artists: Vec::new(),
            xaxis: Axis::default(),
            yaxis: Axis::default(),
            zaxis: Axis::default(),
            view: View::default(),
            title: None,
            legend: None,
            colorbar: None,
            aspect: Aspect::Auto,
            facecolor: Color::WHITE,
            frame_on: true,
            color_cycle: 0,
        }
    }
}

impl Axes {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a scatter plot of `y` against `x`. Its color is the next color of
    /// the default cycle unless set.
    ///
    /// # Panics
    ///
    /// Panics if `x` and `y` have different lengths.
    pub fn scatter(&mut self, x: impl Into<Vec<f64>>, y: impl Into<Vec<f64>>) -> &mut Scatter {
        let color = self.next_color();
        let mut scatter = Scatter::new(x, y);
        scatter.color(color);
        self.add_artist(scatter)
    }

    /// Add a 3D scatter plot. The axes are then drawn in 3D.
    ///
    /// # Panics
    ///
    /// Panics if `x`, `y` and `z` have different lengths.
    pub fn scatter3d(
        &mut self,
        x: impl Into<Vec<f64>>,
        y: impl Into<Vec<f64>>,
        z: impl Into<Vec<f64>>,
    ) -> &mut Scatter {
        let color = self.next_color();
        let mut scatter = Scatter::new_3d(x, y, z);
        scatter.color(color);
        self.add_artist(scatter)
    }

    /// Add a line through the points `(x, y)`, in order. Its color is the
    /// next color of the default cycle unless set.
    ///
    /// # Panics
    ///
    /// Panics if `x` and `y` have different lengths.
    pub fn plot(&mut self, x: impl Into<Vec<f64>>, y: impl Into<Vec<f64>>) -> &mut Line {
        let color = self.next_color();
        let mut line = Line::new(x, y);
        line.color(color);
        self.add_artist(line)
    }

    /// Add a 3D line. The axes are then drawn in 3D.
    ///
    /// # Panics
    ///
    /// Panics if `x`, `y` and `z` have different lengths.
    pub fn plot3d(
        &mut self,
        x: impl Into<Vec<f64>>,
        y: impl Into<Vec<f64>>,
        z: impl Into<Vec<f64>>,
    ) -> &mut Line {
        let color = self.next_color();
        let mut line = Line::new_3d(x, y, z);
        line.color(color);
        self.add_artist(line)
    }

    /// Add vertical bars of `heights` at the positions `x`. Their color is
    /// the next color of the default cycle unless set. For bars of named
    /// categories, take the positions from [`Axis::category_positions`].
    ///
    /// # Panics
    ///
    /// Panics if `x` and `heights` have different lengths.
    pub fn bar(&mut self, x: impl Into<Vec<f64>>, heights: impl Into<Vec<f64>>) -> &mut Bar {
        let color = self.next_color();
        let mut bar = Bar::new(x, heights, BarOrientation::Vertical);
        bar.color(color);
        self.add_artist(bar)
    }

    /// Add horizontal bars of `widths` at the positions `y`. See [`Axes::bar`].
    ///
    /// # Panics
    ///
    /// Panics if `y` and `widths` have different lengths.
    pub fn barh(&mut self, y: impl Into<Vec<f64>>, widths: impl Into<Vec<f64>>) -> &mut Bar {
        let color = self.next_color();
        let mut bar = Bar::new(y, widths, BarOrientation::Horizontal);
        bar.color(color);
        self.add_artist(bar)
    }

    /// Add 3D bars over the grid of `x` and `y`, `z[j][i]` high at
    /// `(x[i], y[j])`. The axes are then drawn in 3D.
    ///
    /// # Panics
    ///
    /// Panics unless `z` has a row for each y, and each row a height for
    /// each x.
    pub fn bar3d(
        &mut self,
        x: impl Into<Vec<f64>>,
        y: impl Into<Vec<f64>>,
        z: impl Into<Vec<Vec<f64>>>,
    ) -> &mut Bar3D {
        let color = self.next_color();
        let mut bars = Bar3D::new(x, y, z);
        bars.color(color);
        self.add_artist(bars)
    }

    /// Add any artist, and return it to be configured further.
    pub fn add_artist<A: Artist>(&mut self, artist: A) -> &mut A {
        self.artists.push(Box::new(artist));
        let last: &mut dyn Any = self.artists.last_mut().expect("just pushed").as_mut();
        last.downcast_mut::<A>()
            .expect("the artist just pushed is an A")
    }

    /// The artists in the order they were added.
    pub fn artists(&self) -> impl Iterator<Item = &dyn Artist> {
        self.artists.iter().map(|a| a.as_ref())
    }

    /// The `index`-th artist, if it exists and is an `A`.
    pub fn artist_mut<A: Artist>(&mut self, index: usize) -> Option<&mut A> {
        let artist: &mut dyn Any = self.artists.get_mut(index)?.as_mut();
        artist.downcast_mut::<A>()
    }

    /// Take the next color of the default color cycle.
    pub fn next_color(&mut self) -> Color {
        let color = TAB10[self.color_cycle % TAB10.len()];
        self.color_cycle += 1;
        color
    }

    pub fn xaxis(&mut self) -> &mut Axis {
        &mut self.xaxis
    }

    pub fn yaxis(&mut self) -> &mut Axis {
        &mut self.yaxis
    }

    /// The z axis, used when the axes are 3D.
    pub fn zaxis(&mut self) -> &mut Axis {
        &mut self.zaxis
    }

    /// Whether the axes are drawn in 3D, because an artist has 3D data.
    pub fn is_3d(&self) -> bool {
        self.data_limits().is_some_and(|l| l.z.is_some())
    }

    /// The direction 3D axes are seen from, in degrees: `elev` above the x-y
    /// plane, and `azim` around the z axis. Default `30` and `-60`.
    pub fn view_init(&mut self, elev: f64, azim: f64) -> &mut Self {
        self.view.elev = elev;
        self.view.azim = azim;
        self
    }

    /// How 3D axes turn around the z axis in SVG output; `None` for a still
    /// image. Default: a turn every 12 seconds.
    pub fn set_rotation(&mut self, rotation: Option<Rotation>) -> &mut Self {
        self.view.rotation = rotation;
        self
    }

    /// How 3D axes turn in SVG output; `None` for a still image.
    pub fn rotation(&self) -> Option<Rotation> {
        self.view.rotation
    }

    /// Set the z-axis view limits. See [`Axes::set_xlim`].
    pub fn set_zlim(
        &mut self,
        min: impl Into<Option<f64>>,
        max: impl Into<Option<f64>>,
    ) -> &mut Self {
        self.zaxis.set_lim(min, max);
        self
    }

    pub fn set_zscale(&mut self, scale: Scale) -> &mut Self {
        self.zaxis.set_scale(scale);
        self
    }

    /// The z-axis label, returned to change its style.
    pub fn set_zlabel(&mut self, text: impl Into<RichText>) -> &mut Label {
        self.zaxis.set_label(text)
    }

    /// Set the x-axis view limits. Give `None` for a bound to keep it
    /// autoscaled, and `min > max` to invert the axis.
    pub fn set_xlim(
        &mut self,
        min: impl Into<Option<f64>>,
        max: impl Into<Option<f64>>,
    ) -> &mut Self {
        self.xaxis.set_lim(min, max);
        self
    }

    /// Set the y-axis view limits. See [`Axes::set_xlim`].
    pub fn set_ylim(
        &mut self,
        min: impl Into<Option<f64>>,
        max: impl Into<Option<f64>>,
    ) -> &mut Self {
        self.yaxis.set_lim(min, max);
        self
    }

    pub fn set_xscale(&mut self, scale: Scale) -> &mut Self {
        self.xaxis.set_scale(scale);
        self
    }

    pub fn set_yscale(&mut self, scale: Scale) -> &mut Self {
        self.yaxis.set_scale(scale);
        self
    }

    /// Padding added around the data when autoscaling, as a fraction of the
    /// data range. Default `0.05` for both axes.
    pub fn set_margins(&mut self, x: f64, y: f64) -> &mut Self {
        self.xaxis.set_margin(x);
        self.yaxis.set_margin(y);
        self
    }

    /// Put x ticks at these positions instead of choosing them.
    pub fn set_xticks(&mut self, values: impl Into<Vec<f64>>) -> &mut Self {
        self.xaxis.set_ticks(values);
        self
    }

    /// Put y ticks at these positions instead of choosing them.
    pub fn set_yticks(&mut self, values: impl Into<Vec<f64>>) -> &mut Self {
        self.yaxis.set_ticks(values);
        self
    }

    /// Label the ticks set by [`Axes::set_xticks`] with these, in order.
    pub fn set_xticklabels<S: Into<String>>(
        &mut self,
        labels: impl IntoIterator<Item = S>,
    ) -> &mut Self {
        self.xaxis.set_ticklabels(labels);
        self
    }

    /// Label the ticks set by [`Axes::set_yticks`] with these, in order.
    pub fn set_yticklabels<S: Into<String>>(
        &mut self,
        labels: impl IntoIterator<Item = S>,
    ) -> &mut Self {
        self.yaxis.set_ticklabels(labels);
        self
    }

    /// The x-axis label, returned to change its style.
    pub fn set_xlabel(&mut self, text: impl Into<RichText>) -> &mut Label {
        self.xaxis.set_label(text)
    }

    /// The y-axis label, returned to change its style.
    pub fn set_ylabel(&mut self, text: impl Into<RichText>) -> &mut Label {
        self.yaxis.set_label(text)
    }

    /// The title above the axes, returned to change its style.
    pub fn set_title(&mut self, text: impl Into<RichText>) -> &mut Label {
        self.title.insert(Label::new(text, 12.0))
    }

    /// Show or hide grid lines on both axes. Use [`Axis::grid`] for one axis
    /// and [`Axis::set_grid_style`] to style them.
    pub fn grid(&mut self, visible: bool) -> &mut Self {
        self.xaxis.grid(visible);
        self.yaxis.grid(visible);
        self
    }

    /// Show a legend of the labeled artists, and return it to configure it.
    pub fn legend(&mut self) -> &mut Legend {
        self.legend.get_or_insert_with(Legend::default)
    }

    /// Show a colorbar to the right, for the colors the `artist`-th artist
    /// (in the order they were added) maps its values to, and return it to
    /// configure it. It replaces any colorbar shown before. The axes area
    /// shrinks to make room for it; nothing is shown if the artist does not
    /// map values to colors.
    pub fn colorbar(&mut self, artist: usize) -> &mut Colorbar {
        self.colorbar.insert(Colorbar::new(artist))
    }

    /// The colorbar shown, if any.
    pub fn colorbar_mut(&mut self) -> Option<&mut Colorbar> {
        self.colorbar.as_mut()
    }

    pub fn remove_colorbar(&mut self) -> &mut Self {
        self.colorbar = None;
        self
    }

    pub fn remove_legend(&mut self) -> &mut Self {
        self.legend = None;
        self
    }

    pub fn set_aspect(&mut self, aspect: Aspect) -> &mut Self {
        self.aspect = aspect;
        self
    }

    /// Background color of the plotting area.
    pub fn set_facecolor(&mut self, color: impl Into<Color>) -> &mut Self {
        self.facecolor = color.into();
        self
    }

    /// Whether to draw the frame around the plotting area.
    pub fn set_frame_on(&mut self, on: bool) -> &mut Self {
        self.frame_on = on;
        self
    }

    /// The x-axis view limits, autoscaled from the data where not set.
    pub fn get_xlim(&self) -> Interval {
        let data = self.data_limits().map(|l| l.x);
        view_limits(&self.xaxis, data, &self.sticky_edges(0))
    }

    /// The y-axis view limits, autoscaled from the data where not set.
    pub fn get_ylim(&self) -> Interval {
        let data = self.data_limits().map(|l| l.y);
        view_limits(&self.yaxis, data, &self.sticky_edges(1))
    }

    /// The z-axis view limits, autoscaled from the data where not set.
    pub fn get_zlim(&self) -> Interval {
        let data = self.data_limits().and_then(|l| l.z);
        view_limits(&self.zaxis, data, &self.sticky_edges(2))
    }

    fn data_limits(&self) -> Option<DataLimits> {
        let scales = [self.xaxis.scale, self.yaxis.scale, self.zaxis.scale];
        self.artists
            .iter()
            .filter_map(|a| a.data_limits(scales))
            .reduce(|a, b| a.union(&b))
    }

    /// The sticky edges of every artist on axis `i`: 0 for x, 1 for y, 2 for z.
    fn sticky_edges(&self, i: usize) -> Vec<f64> {
        self.artists
            .iter()
            .flat_map(|a| a.sticky_edges()[i].clone())
            .collect()
    }

    fn projection(&self, rect: Rect) -> Projection3D {
        Projection3D {
            rect,
            lims: [self.get_xlim(), self.get_ylim(), self.get_zlim()],
            scales: [self.xaxis.scale, self.yaxis.scale, self.zaxis.scale],
            view: self.view,
        }
    }

    /// The transform into `rect`, shrunk to keep the aspect ratio if one is set.
    pub(crate) fn transform(&self, rect: Rect) -> Transform {
        let (xlim, ylim) = (self.get_xlim(), self.get_ylim());
        let (xscale, yscale) = (self.xaxis.scale, self.yaxis.scale);
        let ratio = match self.aspect {
            Aspect::Auto => None,
            Aspect::Equal => Some(1.0),
            Aspect::Ratio(r) => Some(r),
        };
        let rect = match ratio {
            Some(ratio) => {
                let dx = (xscale.forward(xlim.1) - xscale.forward(xlim.0)).abs();
                let dy = (yscale.forward(ylim.1) - yscale.forward(ylim.0)).abs();
                fit_aspect(rect, ratio * dy / dx)
            }
            None => rect,
        };
        Transform {
            rect,
            xlim,
            ylim,
            xscale,
            yscale,
        }
    }

    /// Draw the axes into `rect`. `id` must be unique in the document.
    pub(crate) fn render(&self, rect: Rect, dpi: f64, target: Target, id: &str) -> Group {
        let colorbar = self.colorbar.as_ref().and_then(|c| {
            let mapping = self.artists.get(c.artist())?.color_mapping()?;
            Some((c, mapping))
        });
        let full_width = rect.width;
        let rect = match colorbar {
            Some(_) => Rect {
                width: rect.width * (1.0 - colorbar::FRACTION - colorbar::PAD),
                ..rect
            },
            None => rect,
        };
        let transform = self.transform(rect);
        let rect = transform.rect;
        let projection = self.is_3d().then(|| self.projection(rect));
        let ctx = RenderContext {
            transform: &transform,
            dpi,
            projection: projection.as_ref(),
            target,
        };

        let mut artists: Vec<&dyn Artist> = self.artists().collect();
        // NOTE: Stable sort, so artists with the same zorder keep their order
        artists.sort_by(|a, b| a.zorder().total_cmp(&b.zorder()));

        let mut group = Group::new().set("id", id.to_string());
        group = match &projection {
            Some(projection) => group.add(self.render_3d(&artists, &ctx, projection)),
            None => group.add(self.render_2d(&artists, &ctx, id)),
        };

        if let Some(title) = &self.title {
            let at = Placement::new(
                rect.x + rect.width / 2.0,
                rect.y - ctx.points_to_px(6.0),
                HAlign::Center,
                VAlign::Bottom,
            );
            let style = title.style;
            group = group.add(text::draw(
                &title.text,
                ctx.points_to_px(style.fontsize),
                style.color,
                style.bold,
                at,
            ));
        }

        if let Some((colorbar, mapping)) = &colorbar {
            let bar = Colorbar::place(rect, full_width);
            group = group.add(colorbar.render(mapping, bar, dpi, &format!("{id}-colorbar")));
        }

        if let Some(legend) = &self.legend {
            let occupied: Vec<(f64, f64)> = self
                .artists()
                .flat_map(|a| a.display_points(&ctx))
                .collect();
            group = group.add(legend.render(&artists, &ctx, &occupied));
        }
        group
    }
}

impl Axes {
    /// The background, grid, artists clipped to the axes area, frame and axes.
    fn render_2d(&self, artists: &[&dyn Artist], ctx: &RenderContext, id: &str) -> Group {
        let (transform, dpi) = (ctx.transform, ctx.dpi);
        let rect = transform.rect;
        let clip_id = format!("{id}-clip");

        let mut group = Group::new()
            .add(
                Definitions::new().add(
                    ClipPath::new()
                        .set("id", clip_id.clone())
                        .add(rect_element(rect)),
                ),
            )
            .add(
                rect_element(rect)
                    .set("fill", self.facecolor.to_hex_rgb())
                    .set("fill-opacity", self.facecolor.a),
            )
            .add(self.xaxis.render_grid(Orientation::X, transform, dpi))
            .add(self.yaxis.render_grid(Orientation::Y, transform, dpi));

        let mut content = Group::new().set("clip-path", format!("url(#{clip_id})"));
        for artist in artists {
            content = content.add(artist.render(ctx));
        }
        group = group.add(content);

        if self.frame_on {
            group = group.add(
                rect_element(rect)
                    .set("fill", "none")
                    .set("stroke", "black")
                    .set("stroke-width", px(ctx.points_to_px(0.8))),
            );
        }
        group
            .add(self.xaxis.render(Orientation::X, transform, dpi))
            .add(self.yaxis.render(Orientation::Y, transform, dpi))
    }

    /// The box with its axes, then the artists over it.
    fn render_3d(
        &self,
        artists: &[&dyn Artist],
        ctx: &RenderContext,
        projection: &Projection3D,
    ) -> Group {
        let mut group = Group::new();
        if self.frame_on {
            let axes = [&self.xaxis, &self.yaxis, &self.zaxis];
            group = group.add(axes3d::render_frame(projection, axes, ctx.dpi));
        }
        for artist in artists {
            group = group.add(artist.render(ctx));
        }
        group
    }
}

fn rect_element(rect: Rect) -> Rectangle {
    Rectangle::new()
        .set("x", px(rect.x))
        .set("y", px(rect.y))
        .set("width", px(rect.width))
        .set("height", px(rect.height))
}

/// The largest rectangle centered in `rect` whose height is `ratio` times its width.
fn fit_aspect(rect: Rect, ratio: f64) -> Rect {
    if !ratio.is_finite() || ratio <= 0.0 {
        return rect;
    }
    let (width, height) = if rect.height / rect.width > ratio {
        (rect.width, rect.width * ratio)
    } else {
        (rect.height / ratio, rect.height)
    };
    Rect::new(
        rect.x + (rect.width - width) / 2.0,
        rect.y + (rect.height - height) / 2.0,
        width,
        height,
    )
}

/// Combine the limits set on `axis` with the data limits, padded by the
/// axis margin, for the bounds left unset. The padding stops at the
/// `sticky` values the data reaches, as at the base of bars.
fn view_limits(axis: &Axis, data: Option<Interval>, sticky: &[f64]) -> Interval {
    let (user, scale) = (axis.lim, axis.scale);
    if let (Some(min), Some(max)) = user {
        return (min, max);
    }
    let auto = match data {
        Some((min, max)) => {
            // NOTE: Pad in the scale's own space, so log axes are padded evenly
            let (mut lo, mut hi) = (scale.forward(min), scale.forward(max));
            if hi - lo == 0.0 {
                let delta = if lo == 0.0 { 0.05 } else { lo.abs() * 0.05 };
                lo -= delta;
                hi += delta;
            }
            let pad = (hi - lo) * axis.margin;
            let sticky: Vec<f64> = sticky
                .iter()
                .filter(|v| scale.is_valid(**v))
                .map(|v| scale.forward(*v))
                .collect();
            let padded_lo = sticky
                .iter()
                .filter(|v| (lo - pad..=lo).contains(*v))
                .fold(lo - pad, |bound, v| bound.max(*v));
            let padded_hi = sticky
                .iter()
                .filter(|v| (hi..=hi + pad).contains(*v))
                .fold(hi + pad, |bound, v| bound.min(*v));
            (scale.inverse(padded_lo), scale.inverse(padded_hi))
        }
        None => match scale {
            Scale::Linear => (0.0, 1.0),
            Scale::Log => (1.0, 10.0),
        },
    };
    (user.0.unwrap_or(auto.0), user.1.unwrap_or(auto.1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autoscales_with_margins() {
        let mut ax = Axes::new();
        ax.scatter(vec![0.0, 10.0], vec![-1.0, 1.0]);
        assert_eq!(ax.get_xlim(), (-0.5, 10.5));
        assert_eq!(ax.get_ylim(), (-1.1, 1.1));
    }

    #[test]
    fn does_not_pad_past_the_base_of_bars() {
        let mut ax = Axes::new();
        ax.bar(vec![0.0, 1.0], vec![2.0, 4.0]);
        assert_eq!(ax.get_ylim(), (0.0, 4.2));
        let mut ax = Axes::new();
        ax.bar(vec![0.0, 1.0], vec![-2.0, 4.0]);
        assert_eq!(ax.get_ylim(), (-2.3, 4.3));
    }

    #[test]
    fn keeps_user_limits() {
        let mut ax = Axes::new();
        ax.scatter(vec![0.0, 10.0], vec![0.0, 10.0]);
        ax.set_xlim(2.0, None).set_ylim(5.0, -5.0);
        assert_eq!(ax.get_xlim(), (2.0, 10.5));
        assert_eq!(ax.get_ylim(), (5.0, -5.0));
    }

    #[test]
    fn cycles_colors() {
        let mut ax = Axes::new();
        ax.scatter(vec![0.0], vec![0.0]);
        let second = ax.next_color();
        assert_eq!(second, TAB10[1]);
    }

    #[test]
    fn returns_typed_artists() {
        let mut ax = Axes::new();
        ax.scatter(vec![0.0], vec![0.0]).label("a");
        assert_eq!(ax.artist_mut::<Scatter>(0).unwrap().len(), 1);
        assert!(ax.artist_mut::<Scatter>(1).is_none());
    }

    #[test]
    fn keeps_equal_aspect() {
        let mut ax = Axes::new();
        ax.set_xlim(0.0, 2.0)
            .set_ylim(0.0, 1.0)
            .set_aspect(Aspect::Equal);
        let t = ax.transform(Rect::new(0.0, 0.0, 100.0, 100.0));
        assert_eq!(t.rect, Rect::new(0.0, 25.0, 100.0, 50.0));
    }
}
