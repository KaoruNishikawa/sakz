//! A plotting area: a coordinate system and the artists drawn in it.

use std::any::Any;
use std::str::FromStr;

use svg::node::element::{ClipPath, Definitions, Group, Rectangle as SvgRectangle};

use crate::artists::grid3d::{self, GridParts};
use crate::artists::{
    px, Artist, Bar, Bar3D, BarOrientation, BoxPlot, BoxPlot3D, Contour, Contour3D, Heatmap,
    Heatmap3D, Histogram, Histogram3D, Line, Mesh, Quiver, Quiver3D, RenderContext, Scatter,
    Streamplot, Streamplot3D, Surface, Target,
};
use crate::axes3d;
use crate::axis::{Axis, AxisName, Orientation};
use crate::colorbar::{self, Colorbar};
use crate::error::{Error, Result};
use crate::legend::Legend;
use crate::projection::{Moment, Projection3D, Rotation, View};
use crate::spin;
use crate::style::{Color, Steps, TAB10};
use crate::text::{self, HorizontalAlignment, Label, Placement, RichText, VerticalAlignment};
use crate::transform::{DataLimits, Interval, Rectangle, Scale, Transform};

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
/// Create plots with methods such as [`Axes::line`] and [`Axes::scatter`],
/// and configure each axis through [`Axes::axis`].
///
/// Axes holding 3D data, such as from [`Axes::line3d`] or [`Axes::scatter3d`],
/// are drawn in 3D, seen from [`Axes::set_view`], and turning in SVG and
/// AVIF output unless [`Axes::set_rotation`] turns that off.
#[derive(Clone)]
pub struct Axes {
    artists: Vec<Box<dyn Artist>>,
    /// The x, y and z axes, in that order.
    axes: [Axis; 3],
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
            axes: Default::default(),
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
    pub fn line(&mut self, x: impl Into<Vec<f64>>, y: impl Into<Vec<f64>>) -> &mut Line {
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
    pub fn line3d(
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

    /// Add a step plot of `y` against `x`, changing value at the start of
    /// each interval unless [`Line::steps`] says otherwise, as matplotlib's
    /// `step`. Its color is the next color of the default cycle unless set.
    ///
    /// # Panics
    ///
    /// Panics if `x` and `y` have different lengths.
    pub fn step(&mut self, x: impl Into<Vec<f64>>, y: impl Into<Vec<f64>>) -> &mut Line {
        self.line(x, y).steps(Steps::Pre)
    }

    /// Add a 3D step plot: `z` steps along the path through `(x, y)`, as
    /// [`Axes::step`] does `y` along `x`. The axes are then drawn in 3D.
    ///
    /// # Panics
    ///
    /// Panics if `x`, `y` and `z` have different lengths.
    pub fn step3d(
        &mut self,
        x: impl Into<Vec<f64>>,
        y: impl Into<Vec<f64>>,
        z: impl Into<Vec<f64>>,
    ) -> &mut Line {
        self.line3d(x, y, z).steps(Steps::Pre)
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

    /// Add a box plot: a box for each set of values in `datasets`, at
    /// `positions` on x, in the next color of the default cycle unless set.
    ///
    /// # Panics
    ///
    /// Panics if `positions` and `datasets` have different lengths.
    pub fn boxplot(
        &mut self,
        positions: impl Into<Vec<f64>>,
        datasets: impl Into<Vec<Vec<f64>>>,
    ) -> &mut BoxPlot {
        let color = self.next_color();
        let mut boxes = BoxPlot::new(positions, datasets, BarOrientation::Vertical);
        boxes.color(color);
        self.add_artist(boxes)
    }

    /// Add a box plot lying along x, with `positions` on y. See
    /// [`Axes::boxplot`].
    ///
    /// # Panics
    ///
    /// Panics if `positions` and `datasets` have different lengths.
    pub fn boxploth(
        &mut self,
        positions: impl Into<Vec<f64>>,
        datasets: impl Into<Vec<Vec<f64>>>,
    ) -> &mut BoxPlot {
        let color = self.next_color();
        let mut boxes = BoxPlot::new(positions, datasets, BarOrientation::Horizontal);
        boxes.color(color);
        self.add_artist(boxes)
    }

    /// Add a 3D box plot over the grid of `x` and `y`: a box for the set of
    /// values `datasets[j][i]` at `(x[i], y[j])`, in the next color of the
    /// default cycle unless set. The axes are then drawn in 3D.
    ///
    /// # Panics
    ///
    /// Panics unless `datasets` has a row for each y, and each row a set for
    /// each x.
    pub fn boxplot3d(
        &mut self,
        x: impl Into<Vec<f64>>,
        y: impl Into<Vec<f64>>,
        datasets: impl Into<Vec<Vec<Vec<f64>>>>,
    ) -> &mut BoxPlot3D {
        let color = self.next_color();
        let mut boxes = BoxPlot3D::new(x, y, datasets);
        boxes.color(color);
        self.add_artist(boxes)
    }

    /// Add a heatmap: cells over the grid of `x` and `y`, colored by
    /// `values[j][i]` at `(x[i], y[j])`.
    ///
    /// # Panics
    ///
    /// Panics unless `values` has a row for each y, and each row a value for
    /// each x.
    pub fn heatmap(
        &mut self,
        x: impl Into<Vec<f64>>,
        y: impl Into<Vec<f64>>,
        values: impl Into<Vec<Vec<f64>>>,
    ) -> &mut Heatmap {
        self.add_artist(Heatmap::new(x, y, values))
    }

    /// Add a 3D heatmap: boxes over the grid of `x`, `y` and `z`, colored by
    /// `values[k][j][i]` at `(x[i], y[j], z[k])`. The axes are then drawn in
    /// 3D.
    ///
    /// # Panics
    ///
    /// Panics unless `values` has a layer for each z, each layer a row for
    /// each y, and each row a value for each x.
    pub fn heatmap3d(
        &mut self,
        x: impl Into<Vec<f64>>,
        y: impl Into<Vec<f64>>,
        z: impl Into<Vec<f64>>,
        values: impl Into<Vec<Vec<Vec<f64>>>>,
    ) -> &mut Heatmap3D {
        self.add_artist(Heatmap3D::new(x, y, z, values))
    }

    /// Add a contour plot of `values[j][i]` at `(x[i], y[j])`: lines where
    /// the values cross about 7 levels at round values, colored by level,
    /// unless set.
    ///
    /// # Panics
    ///
    /// Panics unless `values` has a row for each y, and each row a value for
    /// each x.
    pub fn contour(
        &mut self,
        x: impl Into<Vec<f64>>,
        y: impl Into<Vec<f64>>,
        values: impl Into<Vec<Vec<f64>>>,
    ) -> &mut Contour {
        self.add_artist(Contour::new(x, y, values))
    }

    /// Add a 3D contour plot of `values[j][i]` at `(x[i], y[j])`: the lines
    /// of [`Axes::contour`], each lifted to its level on z. The axes are then
    /// drawn in 3D.
    ///
    /// # Panics
    ///
    /// Panics unless `values` has a row for each y, and each row a value for
    /// each x.
    pub fn contour3d(
        &mut self,
        x: impl Into<Vec<f64>>,
        y: impl Into<Vec<f64>>,
        values: impl Into<Vec<Vec<f64>>>,
    ) -> &mut Contour3D {
        self.add_artist(Contour3D::new(x, y, values))
    }

    /// Add a surface through the heights `z[j][i]` at `(x[i], y[j])`, in
    /// the next color of the default cycle unless set. The axes are then
    /// drawn in 3D.
    ///
    /// # Panics
    ///
    /// Panics unless `z` has a row for each y, and each row a height for
    /// each x.
    pub fn surface(
        &mut self,
        x: impl Into<Vec<f64>>,
        y: impl Into<Vec<f64>>,
        z: impl Into<Vec<Vec<f64>>>,
    ) -> &mut Surface {
        let color = self.next_color();
        let mut surface = Surface::new(x, y, z);
        surface.color(color);
        self.add_artist(surface)
    }

    /// Add a mesh: lines between neighboring points of the heights
    /// `z[j][i]` at `(x[i]`, `y[j])`, in the next color of the default cycle
    /// unless set. Over a surface of the same grid, they are its edges. The
    /// axes are then drawn in 3D.
    ///
    /// # Panics
    ///
    /// Panics unless `z` has a row for each y, and each row a height for
    /// each x.
    pub fn mesh(
        &mut self,
        x: impl Into<Vec<f64>>,
        y: impl Into<Vec<f64>>,
        z: impl Into<Vec<Vec<f64>>>,
    ) -> &mut Mesh {
        let color = self.next_color();
        let mut mesh = Mesh::new(x, y, z);
        mesh.color(color);
        self.add_artist(mesh)
    }

    /// Add a histogram of `values`, in 10 bins of the same width over their
    /// range unless set. Its color is the next color of the default cycle
    /// unless set.
    pub fn histogram(&mut self, values: impl Into<Vec<f64>>) -> &mut Histogram {
        let color = self.next_color();
        let mut histogram = Histogram::new(values);
        histogram.color(color);
        self.add_artist(histogram)
    }

    /// Add a 3D histogram of the points `(x[k], y[k])`: a bar on each bin
    /// of a grid, as high as the number of points in it. The bins are 10 by
    /// 10 of the same width over the range of the points unless set, and the
    /// color is the next color of the default cycle unless set. The axes are
    /// then drawn in 3D.
    ///
    /// # Panics
    ///
    /// Panics if `x` and `y` have different lengths.
    pub fn histogram3d(
        &mut self,
        x: impl Into<Vec<f64>>,
        y: impl Into<Vec<f64>>,
    ) -> &mut Histogram3D {
        let color = self.next_color();
        let mut histogram = Histogram3D::new(x, y);
        histogram.color(color);
        self.add_artist(histogram)
    }

    /// Add a quiver plot: an arrow at each point `(x[k], y[k])` along the
    /// vector `(u[k], v[k])`, in the next color of the default cycle unless
    /// set.
    ///
    /// # Panics
    ///
    /// Panics unless `x`, `y`, `u` and `v` have the same length.
    pub fn quiver(
        &mut self,
        x: impl Into<Vec<f64>>,
        y: impl Into<Vec<f64>>,
        u: impl Into<Vec<f64>>,
        v: impl Into<Vec<f64>>,
    ) -> &mut Quiver {
        let color = self.next_color();
        let mut quiver = Quiver::new(x, y, u, v);
        quiver.color(color);
        self.add_artist(quiver)
    }

    /// Add a 3D quiver plot: an arrow at each point `(x[k], y[k], z[k])`
    /// along the vector `(u[k], v[k], w[k])`, in the next color of the
    /// default cycle unless set. The axes are then drawn in 3D.
    ///
    /// # Panics
    ///
    /// Panics unless all six have the same length.
    pub fn quiver3d(
        &mut self,
        x: impl Into<Vec<f64>>,
        y: impl Into<Vec<f64>>,
        z: impl Into<Vec<f64>>,
        u: impl Into<Vec<f64>>,
        v: impl Into<Vec<f64>>,
        w: impl Into<Vec<f64>>,
    ) -> &mut Quiver3D {
        let color = self.next_color();
        let mut quiver = Quiver3D::new(x, y, z, u, v, w);
        quiver.color(color);
        self.add_artist(quiver)
    }

    /// Add a stream plot: lines that follow the vectors `(u[j][i], v[j][i])`
    /// at `(x[i], y[j])` on a grid, spread evenly over it, in the next color
    /// of the default cycle unless set.
    ///
    /// # Panics
    ///
    /// Panics unless `u` and `v` have a row for each y, and each row a value
    /// for each x.
    pub fn streamplot(
        &mut self,
        x: impl Into<Vec<f64>>,
        y: impl Into<Vec<f64>>,
        u: impl Into<Vec<Vec<f64>>>,
        v: impl Into<Vec<Vec<f64>>>,
    ) -> &mut Streamplot {
        let color = self.next_color();
        let mut streamplot = Streamplot::new(x, y, u, v);
        streamplot.color(color);
        self.add_artist(streamplot)
    }

    /// Add a 3D stream plot: lines that follow the vectors
    /// `(u[k][j][i], v[k][j][i], w[k][j][i])` at `(x[i], y[j], z[k])` on a
    /// grid, spread evenly through it, in the next color of the default
    /// cycle unless set. The axes are then drawn in 3D.
    ///
    /// # Panics
    ///
    /// Panics unless `u`, `v` and `w` have a layer for each z, each layer a
    /// row for each y, and each row a value for each x.
    pub fn streamplot3d(
        &mut self,
        x: impl Into<Vec<f64>>,
        y: impl Into<Vec<f64>>,
        z: impl Into<Vec<f64>>,
        u: impl Into<Vec<Vec<Vec<f64>>>>,
        v: impl Into<Vec<Vec<Vec<f64>>>>,
        w: impl Into<Vec<Vec<Vec<f64>>>>,
    ) -> &mut Streamplot3D {
        let color = self.next_color();
        let mut streamplot = Streamplot3D::new(x, y, z, u, v, w);
        streamplot.color(color);
        self.add_artist(streamplot)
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

    /// The x, y or z axis, to set its limits, scale, ticks and label. The z
    /// axis is used when the axes are 3D.
    ///
    /// ```
    /// use sakz::{AxisName, Scale};
    ///
    /// let mut ax = sakz::Axes::new();
    /// ax.axis(AxisName::X).set_limits(0.0, 10.0).set_scale(Scale::Log);
    /// ax.axis(AxisName::Y).set_label("speed $v$");
    /// ```
    pub fn axis(&mut self, name: AxisName) -> &mut Axis {
        &mut self.axes[name.index()]
    }

    /// Whether the axes are drawn in 3D, because an artist has 3D data.
    pub fn is_3d(&self) -> bool {
        self.data_limits().is_some_and(|l| l.z.is_some())
    }

    /// The direction 3D axes are seen from, in degrees: `elevation` above the x-y
    /// plane, and `azimuth` around the z axis. Default `30` and `-60`.
    pub fn set_view(&mut self, elevation: f64, azimuth: f64) -> &mut Self {
        self.view.elevation = elevation;
        self.view.azimuth = azimuth;
        self
    }

    /// How 3D axes turn around the z axis in SVG and AVIF output; `None`
    /// for a still image. Default: a turn every 12 seconds, in 120 frames in
    /// AVIF output.
    pub fn set_rotation(&mut self, rotation: Option<Rotation>) -> &mut Self {
        self.view.rotation = rotation;
        self
    }

    /// How 3D axes turn in SVG and AVIF output; `None` for a still image.
    pub fn rotation(&self) -> Option<Rotation> {
        self.view.rotation
    }

    /// Padding added around the data when autoscaling, as a fraction of the
    /// data range. Default `0.05` for both axes.
    pub fn set_margins(&mut self, x: f64, y: f64) -> &mut Self {
        self.axis(AxisName::X).set_margin(x);
        self.axis(AxisName::Y).set_margin(y);
        self
    }

    /// The title above the axes, returned to change its style.
    pub fn set_title(&mut self, text: impl Into<RichText>) -> &mut Label {
        self.title.insert(Label::new(text, 12.0))
    }

    /// Show or hide grid lines on the x and y axes. Use [`Axis::grid`] for
    /// one axis and [`Axis::set_grid_style`] to style them.
    pub fn grid(&mut self, visible: bool) -> &mut Self {
        self.axis(AxisName::X).grid(visible);
        self.axis(AxisName::Y).grid(visible);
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

    /// The view limits of an axis, autoscaled from the data where not set.
    pub fn get_limits(&self, name: AxisName) -> Interval {
        self.limits(self.data_limits().as_ref())[name.index()]
    }

    /// The view limits of the x, y and z axes, given the `data` limits.
    fn limits(&self, data: Option<&DataLimits>) -> [Interval; 3] {
        let data = [data.map(|l| l.x), data.map(|l| l.y), data.and_then(|l| l.z)];
        let mut sticky: [Vec<f64>; 3] = Default::default();
        for artist in &self.artists {
            for (all, edges) in sticky.iter_mut().zip(artist.sticky_edges()) {
                all.extend(edges);
            }
        }
        AxisName::ALL.map(|name| {
            let i = name.index();
            view_limits(&self.axes[i], data[i], &sticky[i])
        })
    }

    fn scales(&self) -> [Scale; 3] {
        self.axes.each_ref().map(|a| a.scale)
    }

    fn data_limits(&self) -> Option<DataLimits> {
        let scales = self.scales();
        self.artists
            .iter()
            .filter_map(|a| a.data_limits(scales))
            .reduce(|a, b| a.union(&b))
    }

    fn projection(
        &self,
        rectangle: Rectangle,
        limits: [Interval; 3],
        moment: Moment,
    ) -> Projection3D {
        Projection3D {
            rectangle,
            limits,
            scales: self.scales(),
            view: self.view.at(moment),
        }
    }

    /// The transform of the view `limits` into `rectangle`, shrunk to keep
    /// the aspect ratio if one is set.
    fn transform(&self, rectangle: Rectangle, [x_limits, y_limits, _]: [Interval; 3]) -> Transform {
        let [x_scale, y_scale, _] = self.scales();
        let ratio = match self.aspect {
            Aspect::Auto => None,
            Aspect::Equal => Some(1.0),
            Aspect::Ratio(r) => Some(r),
        };
        let rectangle = match ratio {
            Some(ratio) => {
                let dx = (x_scale.forward(x_limits.1) - x_scale.forward(x_limits.0)).abs();
                let dy = (y_scale.forward(y_limits.1) - y_scale.forward(y_limits.0)).abs();
                fit_aspect(rectangle, ratio * dy / dx)
            }
            None => rectangle,
        };
        Transform {
            rectangle,
            x_limits,
            y_limits,
            x_scale,
            y_scale,
        }
    }

    /// Draw the axes into `rectangle`, 3D ones at `moment` of their turn.
    /// `id` must be unique in the document.
    pub(crate) fn render(
        &self,
        rectangle: Rectangle,
        dpi: f64,
        target: Target,
        moment: Moment,
        id: &str,
    ) -> Group {
        let colorbar = self.colorbar.as_ref().and_then(|c| {
            let mapping = self.artists.get(c.artist())?.color_mapping()?;
            Some((c, mapping))
        });
        let full_width = rectangle.width;
        let rectangle = match colorbar {
            Some(_) => Rectangle {
                width: rectangle.width * (1.0 - colorbar::FRACTION - colorbar::PAD),
                ..rectangle
            },
            None => rectangle,
        };
        let data = self.data_limits();
        let limits = self.limits(data.as_ref());
        let transform = self.transform(rectangle, limits);
        let rectangle = transform.rectangle;
        let is_3d = data.is_some_and(|l| l.z.is_some());
        let projection = is_3d.then(|| self.projection(rectangle, limits, moment));
        let ctx = RenderContext {
            transform: &transform,
            dpi,
            projection: projection.as_ref(),
            target,
            id,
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
                rectangle.x + rectangle.width / 2.0,
                rectangle.y - ctx.points_to_pixels(6.0),
                HorizontalAlignment::Center,
                VerticalAlignment::Bottom,
            );
            let style = title.style;
            group = group.add(text::draw(
                &title.text,
                ctx.points_to_pixels(style.fontsize),
                style.color,
                style.bold,
                at,
            ));
        }

        if let Some((colorbar, mapping)) = &colorbar {
            let bar = Colorbar::place(rectangle, full_width);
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
        let [xaxis, yaxis, _] = &self.axes;
        let rectangle = transform.rectangle;
        let clip_id = format!("{id}-clip");

        let mut group = Group::new()
            .add(
                Definitions::new().add(
                    ClipPath::new()
                        .set("id", clip_id.clone())
                        .add(rectangle_element(rectangle)),
                ),
            )
            .add(
                rectangle_element(rectangle)
                    .set("fill", self.facecolor.to_hex_rgb())
                    .set("fill-opacity", self.facecolor.a),
            )
            .add(xaxis.render_grid(Orientation::X, transform, dpi))
            .add(yaxis.render_grid(Orientation::Y, transform, dpi));

        let mut content = Group::new().set("clip-path", format!("url(#{clip_id})"));
        for (k, artist) in artists.iter().enumerate() {
            content = content.add(render_artist(*artist, ctx, k));
        }
        group = group.add(content);

        if self.frame_on {
            group = group.add(
                rectangle_element(rectangle)
                    .set("fill", "none")
                    .set("stroke", "black")
                    .set("stroke-width", px(ctx.points_to_pixels(0.8))),
            );
        }
        group
            .add(xaxis.render(Orientation::X, transform, dpi))
            .add(yaxis.render(Orientation::Y, transform, dpi))
    }

    /// The box with its axes, then the artists over it. Artists over a grid,
    /// surfaces, meshes and the lines of 3D contour plots with a surface,
    /// are drawn together where the first of them would be, in one order
    /// from back to front.
    fn render_3d(
        &self,
        artists: &[&dyn Artist],
        ctx: &RenderContext,
        projection: &Projection3D,
    ) -> Group {
        // NOTE: Turning with CSS, everything drawn works out its place from
        // the angle the group of the axes animates
        let mut group = match projection.spin() {
            Some(spin) => Group::new()
                .set("class", spin::AXES_CLASS)
                .set("style", spin.style()),
            None => Group::new(),
        };
        if self.frame_on {
            group = group.add(axes3d::render_frame(
                projection,
                self.axes.each_ref(),
                ctx.dpi,
            ));
        }
        let with_surface = artists.iter().any(|a| grid3d::is_surface(*a));
        let mut grid: Vec<Box<dyn GridParts>> = Vec::new();
        let mut grid_at = None;
        let mut drawn = Vec::new();
        for (k, artist) in artists.iter().enumerate() {
            match grid3d::prepare(*artist, ctx, projection, with_surface) {
                Some(parts) => {
                    grid.push(parts);
                    grid_at.get_or_insert(drawn.len());
                }
                None => drawn.push(render_artist(*artist, ctx, k)),
            }
        }
        if let Some(at) = grid_at {
            drawn.insert(at, grid3d::render(ctx, projection, &grid));
        }
        drawn
            .into_iter()
            .fold(group, |group, artist| group.add(artist))
    }
}

/// Draw the `k`-th artist of the axes, with ids of its own.
fn render_artist(artist: &dyn Artist, ctx: &RenderContext, k: usize) -> Group {
    let id = format!("{}-{k}", ctx.id);
    artist.render(&RenderContext { id: &id, ..*ctx })
}

fn rectangle_element(rectangle: Rectangle) -> SvgRectangle {
    SvgRectangle::new()
        .set("x", px(rectangle.x))
        .set("y", px(rectangle.y))
        .set("width", px(rectangle.width))
        .set("height", px(rectangle.height))
}

/// The largest rectangle centered in `rectangle` whose height is `ratio` times its width.
fn fit_aspect(rectangle: Rectangle, ratio: f64) -> Rectangle {
    if !ratio.is_finite() || ratio <= 0.0 {
        return rectangle;
    }
    let (width, height) = if rectangle.height / rectangle.width > ratio {
        (rectangle.width, rectangle.width * ratio)
    } else {
        (rectangle.height / ratio, rectangle.height)
    };
    Rectangle::new(
        rectangle.x + (rectangle.width - width) / 2.0,
        rectangle.y + (rectangle.height - height) / 2.0,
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
        assert_eq!(ax.get_limits(AxisName::X), (-0.5, 10.5));
        assert_eq!(ax.get_limits(AxisName::Y), (-1.1, 1.1));
    }

    #[test]
    fn does_not_pad_past_the_base_of_bars() {
        let mut ax = Axes::new();
        ax.bar(vec![0.0, 1.0], vec![2.0, 4.0]);
        assert_eq!(ax.get_limits(AxisName::Y), (0.0, 4.2));
        let mut ax = Axes::new();
        ax.bar(vec![0.0, 1.0], vec![-2.0, 4.0]);
        assert_eq!(ax.get_limits(AxisName::Y), (-2.3, 4.3));
    }

    #[test]
    fn keeps_user_limits() {
        let mut ax = Axes::new();
        ax.scatter(vec![0.0, 10.0], vec![0.0, 10.0]);
        ax.axis(AxisName::X).set_limits(2.0, None);
        ax.axis(AxisName::Y).set_limits(5.0, -5.0);
        assert_eq!(ax.get_limits(AxisName::X), (2.0, 10.5));
        assert_eq!(ax.get_limits(AxisName::Y), (5.0, -5.0));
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
        ax.axis(AxisName::X).set_limits(0.0, 2.0);
        ax.axis(AxisName::Y).set_limits(0.0, 1.0);
        ax.set_aspect(Aspect::Equal);
        let limits = ax.limits(None);
        let t = ax.transform(Rectangle::new(0.0, 0.0, 100.0, 100.0), limits);
        assert_eq!(t.rectangle, Rectangle::new(0.0, 25.0, 100.0, 50.0));
    }
}
