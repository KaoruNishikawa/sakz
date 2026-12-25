use std::ops::Range;
use std::sync::Arc;

use svg::node::element::{Group, Path};
use svg::node::Blob;

use super::points::{Placed, Points};
use super::{polyline_d, px, Artist, RenderContext, Run, Scatter, Target};
use crate::projection::Point3;
use crate::spin::{self, Cut, Spin};
use crate::style::{Color, Dash, LineFormat, Marker, TAB10};
use crate::transform::{DataLimits, Scale};

/// Runs of at least this many points are simplified before they are drawn,
/// as in matplotlib.
const SIMPLIFY_MIN_POINTS: usize = 128;
/// Points closer than this, in pixels, to the straight line being drawn
/// are merged into it, as matplotlib's `path.simplify_threshold`.
const SIMPLIFY_THRESHOLD: f64 = 1.0 / 9.0;

/// A line plot: the points `(x, y)`, or `(x, y, z)` in 3D, joined in order,
/// with an optional marker at each.
///
/// Create it with [`Axes::line`](crate::Axes::line), then chain setters
/// named after matplotlib's arguments:
///
/// ```
/// use sakz::Dash;
///
/// let mut fig = sakz::Figure::new();
/// fig.subplots(1, 1)[0]
///     .line(vec![1.0, 2.0, 3.0], vec![3.0, 4.0, 2.0])
///     .linestyle(Dash::Dashed)
///     .linewidth(2.0)
///     .marker("o");
/// ```
///
/// The line breaks at points that cannot be shown, such as NaN, or values
/// that are not positive on a log scale.
#[derive(Clone, Debug)]
pub struct Line {
    /// Shared with the scatter plot that draws the markers.
    points: Arc<Points>,
    color: Color,
    linewidth: f64,
    linestyle: Option<Dash>,
    marker: Option<Marker>,
    markersize: f64,
    markerfacecolor: Option<Color>,
    markeredgecolor: Option<Color>,
    markeredgewidth: f64,
    alpha: Option<f64>,
    label: Option<String>,
    zorder: f64,
}

impl Line {
    /// # Panics
    ///
    /// Panics if `x` and `y` have different lengths.
    pub fn new(x: impl Into<Vec<f64>>, y: impl Into<Vec<f64>>) -> Self {
        Self::from_points(Points::new(x.into(), y.into()))
    }

    /// A 3D line. Axes holding it are drawn in 3D.
    ///
    /// # Panics
    ///
    /// Panics if `x`, `y` and `z` have different lengths.
    pub fn new_3d(x: impl Into<Vec<f64>>, y: impl Into<Vec<f64>>, z: impl Into<Vec<f64>>) -> Self {
        Self::from_points(Points::new_3d(x.into(), y.into(), z.into()))
    }

    fn from_points(points: Points) -> Self {
        Self {
            points: Arc::new(points),
            color: TAB10[0],
            linewidth: 1.5,
            linestyle: Some(Dash::Solid),
            marker: None,
            markersize: 6.0,
            markerfacecolor: None,
            markeredgecolor: None,
            markeredgewidth: 1.0,
            alpha: None,
            label: None,
            zorder: 2.0,
        }
    }

    pub fn len(&self) -> usize {
        self.points.len()
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    /// Color of the line, and of the markers unless set.
    pub fn color(&mut self, color: impl Into<Color>) -> &mut Self {
        self.color = color.into();
        self
    }

    /// Line width in points. Default `1.5`.
    pub fn linewidth(&mut self, width: f64) -> &mut Self {
        self.linewidth = width.max(0.0);
        self
    }

    /// The dash pattern, or `None` to draw the markers only. Default solid.
    pub fn linestyle(&mut self, dash: impl Into<Option<Dash>>) -> &mut Self {
        self.linestyle = dash.into();
        self
    }

    /// A marker at each point, as a [`Marker`] or a matplotlib code such as
    /// `"o"`. Default: no markers.
    pub fn marker(&mut self, marker: impl Into<Marker>) -> &mut Self {
        self.marker = Some(marker.into());
        self
    }

    pub fn remove_marker(&mut self) -> &mut Self {
        self.marker = None;
        self
    }

    /// Marker size in points. Default `6`.
    pub fn markersize(&mut self, size: f64) -> &mut Self {
        self.markersize = size.max(0.0);
        self
    }

    /// Fill color of the markers. Default: the line color.
    pub fn markerfacecolor(&mut self, color: impl Into<Color>) -> &mut Self {
        self.markerfacecolor = Some(color.into());
        self
    }

    /// Outline color of the markers. Default: the line color.
    pub fn markeredgecolor(&mut self, color: impl Into<Color>) -> &mut Self {
        self.markeredgecolor = Some(color.into());
        self
    }

    /// Outline width of the markers in points. Default `1`.
    pub fn markeredgewidth(&mut self, width: f64) -> &mut Self {
        self.markeredgewidth = width.max(0.0);
        self
    }

    /// Apply a matplotlib format string, such as `"r--o"`; see [`LineFormat`].
    pub fn format(&mut self, format: LineFormat) -> &mut Self {
        if let Some(color) = format.color {
            self.color = color;
        }
        self.linestyle = if format.has_line() {
            Some(format.dash.unwrap_or_default())
        } else {
            None
        };
        self.marker = format.marker;
        self
    }

    /// Opacity of the line and markers, replacing the alpha of their colors.
    pub fn alpha(&mut self, alpha: f64) -> &mut Self {
        self.alpha = Some(alpha.clamp(0.0, 1.0));
        self
    }

    /// Label shown in the legend.
    pub fn label(&mut self, label: impl Into<String>) -> &mut Self {
        self.label = Some(label.into());
        self
    }

    /// Drawing order; artists with a lower zorder are drawn first. Default `2`,
    /// over scatter plots, as in matplotlib.
    pub fn zorder(&mut self, zorder: f64) -> &mut Self {
        self.zorder = zorder;
        self
    }

    fn with_alpha(&self, color: Color) -> Color {
        self.alpha.map_or(color, |a| color.with_alpha(a))
    }

    /// The lines through `runs` of points of the unit box, turning with the
    /// view through `spin`: a path for each piece of them that lies flat,
    /// joined round, as the pieces meet at their ends.
    fn spinning_lines(
        &self,
        ctx: &RenderContext,
        spin: &Spin,
        runs: &[Run<Point3>],
    ) -> Option<Group> {
        let path = self.line_path(ctx, String::new())?;
        let mut group = Group::new();
        for (name, value) in path.get_attributes() {
            if name != "d" {
                group = group.set(name.as_str(), value.clone());
            }
        }
        let pieces = spin.pieces(runs, Cut::Lines);
        if pieces.len() > runs.len() {
            group = group.set("stroke-linecap", "round");
        }
        let mut out = String::new();
        for (plane, runs) in pieces {
            out.push_str("<path");
            spin.write_shape(&mut out, &plane, &runs, "", None);
            out.push_str("/>");
        }
        Some(spin::restyle(group).add(Blob::new(out)))
    }

    fn line_path(&self, ctx: &RenderContext, d: String) -> Option<Path> {
        let dash = self.linestyle?;
        let width = ctx.points_to_pixels(self.linewidth);
        let color = self.with_alpha(self.color);
        if width <= 0.0 || color.is_transparent() {
            return None;
        }
        let mut path = Path::new()
            .set("d", d)
            .set("fill", "none")
            .set("stroke", color.to_hex_rgb())
            .set("stroke-width", px(width))
            .set("stroke-linejoin", "round")
            // NOTE: As in matplotlib, solid lines project past their ends
            // and dashes stop at theirs
            .set(
                "stroke-linecap",
                if dash == Dash::Solid {
                    "square"
                } else {
                    "butt"
                },
            );
        if color.a < 1.0 {
            path = path.set("stroke-opacity", color.a);
        }
        if let Some(dasharray) = dash.dasharray(width) {
            path = path.set("stroke-dasharray", dasharray);
        }
        Some(path)
    }

    /// The markers, drawn as a scatter plot of the same points.
    fn markers(&self) -> Option<Scatter> {
        let marker = self.marker?;
        let mut scatter = Scatter::from_points(Arc::clone(&self.points));
        let edge = self.markeredgecolor.unwrap_or(self.color);
        // NOTE: Line markers have no inside, and a scatter plot draws them in
        // its face color
        let face = if marker.is_filled() {
            self.markerfacecolor.unwrap_or(self.color)
        } else {
            edge
        };
        scatter
            .marker(marker)
            .size(self.markersize * self.markersize)
            .color(face)
            .edgecolor(edge)
            .linewidth(self.markeredgewidth);
        if let Some(alpha) = self.alpha {
            scatter.alpha(alpha);
        }
        Some(scatter)
    }
}

impl Artist for Line {
    fn data_limits(&self, scales: [Scale; 3]) -> Option<DataLimits> {
        self.points.data_limits(scales)
    }

    fn render(&self, ctx: &RenderContext) -> Group {
        let mut group = Group::new();
        let placed = self.points.place(ctx);
        let runs = runs(&placed);
        let turning = match (ctx.target, ctx.projection) {
            (Target::Vector, Some(projection)) => projection.turn().map(|t| (projection, t)),
            _ => None,
        };
        if let (Target::Vector, Some(projection)) = (ctx.target, ctx.projection) {
            if let Some(spin) = projection.spin() {
                let tolerance = SIMPLIFY_THRESHOLD / projection.camera().zoom();
                let units: Vec<Run<Point3>> = runs
                    .iter()
                    .map(|run| {
                        let run: Vec<Point3> =
                            placed[run.clone()].iter().filter_map(|p| p.unit).collect();
                        Run {
                            points: simplify_3d(&run, tolerance),
                            closed: false,
                        }
                    })
                    .collect();
                if let Some(lines) = self.spinning_lines(ctx, &spin, &units) {
                    group = group.add(lines);
                }
                if let Some(markers) = self.markers() {
                    group = group.add(markers.render(ctx));
                }
                return group;
            }
        }
        let path = match turning {
            // NOTE: Every frame needs the same points, so the line is
            // simplified in the unit box, where it moves by at most the zoom
            // times as much on screen
            Some((projection, turn)) => {
                let camera = projection.camera();
                let tolerance = SIMPLIFY_THRESHOLD / camera.zoom();
                let units: Vec<Vec<Point3>> = runs
                    .iter()
                    .map(|run| {
                        let run: Vec<Point3> =
                            placed[run.clone()].iter().filter_map(|p| p.unit).collect();
                        simplify_3d(&run, tolerance)
                    })
                    .collect();
                let d = polyline_d(
                    units
                        .iter()
                        .map(|run| run.iter().map(|u| camera.project(*u))),
                );
                self.line_path(ctx, d)
                    .map(|path| path.add(turn.polyline(&units)))
            }
            None => {
                let d = polyline_d(
                    runs.iter()
                        .map(|run| simplify(placed[run.clone()].iter().map(|p| p.pixel))),
                );
                self.line_path(ctx, d)
            }
        };
        if let Some(path) = path {
            group = group.add(path);
        }
        if let Some(markers) = self.markers() {
            group = group.add(markers.render(ctx));
        }
        group
    }

    fn legend_handle(&self, ctx: &RenderContext, center: (f64, f64), length: f64) -> Option<Group> {
        let mut group = Group::new();
        let (x, y) = center;
        let d = polyline_d([[(x - length / 2.0, y), (x + length / 2.0, y)]]);
        if let Some(path) = self.line_path(ctx, d) {
            group = group.add(path);
        }
        if let Some(handle) = self
            .markers()
            .and_then(|m| m.legend_handle(ctx, center, length))
        {
            group = group.add(handle);
        }
        Some(group)
    }

    fn display_points(&self, ctx: &RenderContext) -> Vec<(f64, f64)> {
        let placed = self.points.place(ctx);
        runs(&placed)
            .into_iter()
            .flat_map(|run| placed[run].iter().map(|p| p.pixel))
            .collect()
    }

    fn zorder(&self) -> f64 {
        self.zorder
    }

    fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }
}

/// Merge the points of a run, in pixels, that do not move the line by more
/// than [`SIMPLIFY_THRESHOLD`], as matplotlib's path simplification does.
///
/// Points are added to the straight line being drawn while they stay close
/// to it, keeping the farthest point reached forward and backward along it,
/// so spikes are kept. A dense line is then a few points per pixel.
fn simplify(mut run: impl ExactSizeIterator<Item = (f64, f64)>) -> Vec<(f64, f64)> {
    if run.len() < SIMPLIFY_MIN_POINTS {
        return run.collect();
    }
    let Some(first) = run.next() else {
        return Vec::new();
    };
    let rest = run;
    let threshold2 = SIMPLIFY_THRESHOLD * SIMPLIFY_THRESHOLD;
    let mut out = vec![first];
    let mut last = first;
    // NOTE: The line being drawn: its start, direction and the farthest
    // points reached forward and backward along it, with their squared
    // distances, and whether the last point was one of them
    let mut start = first;
    let mut dir = (0.0, 0.0);
    let mut dir2 = 0.0;
    let mut forward = first;
    let mut forward2 = 0.0;
    let mut backward = first;
    let mut backward2 = 0.0;
    let mut last_is_forward = false;
    let mut last_is_backward = false;

    for p in rest {
        if dir2 == 0.0 {
            dir = (p.0 - last.0, p.1 - last.1);
            dir2 = dir.0 * dir.0 + dir.1 * dir.1;
            start = last;
            forward = p;
            forward2 = dir2;
            last_is_forward = true;
            last = p;
            continue;
        }
        let total = (p.0 - start.0, p.1 - start.1);
        let dot = dir.0 * total.0 + dir.1 * total.1;
        let parallel = (dir.0 * dot / dir2, dir.1 * dot / dir2);
        let perpendicular = (total.0 - parallel.0, total.1 - parallel.1);
        if perpendicular.0 * perpendicular.0 + perpendicular.1 * perpendicular.1 < threshold2 {
            let parallel2 = parallel.0 * parallel.0 + parallel.1 * parallel.1;
            last_is_forward = dot > 0.0 && parallel2 > forward2;
            last_is_backward = dot <= 0.0 && parallel2 > backward2;
            if last_is_forward {
                forward = p;
                forward2 = parallel2;
            } else if last_is_backward {
                backward = p;
                backward2 = parallel2;
            }
            last = p;
            continue;
        }

        // NOTE: Draw the line up to the farthest points it reached, ending
        // at the last one seen, then start the next line from there
        match (backward2 > 0.0, last_is_forward) {
            (true, true) => out.extend([backward, forward]),
            (true, false) => out.extend([forward, backward]),
            (false, _) => out.push(forward),
        }
        if !last_is_forward && !last_is_backward {
            out.push(last);
        }
        start = *out.last().expect("never empty");
        dir = (p.0 - last.0, p.1 - last.1);
        dir2 = dir.0 * dir.0 + dir.1 * dir.1;
        forward = p;
        forward2 = dir2;
        backward2 = 0.0;
        last_is_forward = true;
        last_is_backward = false;
        last = p;
    }
    if dir2 != 0.0 {
        out.push(forward);
        if backward2 > 0.0 {
            out.push(backward);
        }
    }
    if out.last() != Some(&last) {
        out.push(last);
    }
    out
}

/// The ranges of `placed` that are runs of consecutive points: the line
/// breaks between them, at points that cannot be shown. Runs of a single
/// point are left out, as they draw nothing.
fn runs(placed: &[Placed]) -> Vec<Range<usize>> {
    let mut runs = Vec::new();
    let mut start = 0;
    for i in 1..=placed.len() {
        let breaks = i == placed.len() || placed[i].index != placed[i - 1].index + 1;
        if breaks {
            if i - start > 1 {
                runs.push(start..i);
            }
            start = i;
        }
    }
    runs
}

/// Drop the points of a run in the unit box that are within `tolerance`
/// of the line through the points kept, by the Ramer-Douglas-Peucker
/// algorithm, which keeps spikes.
fn simplify_3d(run: &[Point3], tolerance: f64) -> Vec<Point3> {
    if run.len() < SIMPLIFY_MIN_POINTS {
        return run.to_vec();
    }
    let mut keep = vec![false; run.len()];
    keep[0] = true;
    keep[run.len() - 1] = true;
    let mut pending = vec![(0, run.len() - 1)];
    while let Some((first, last)) = pending.pop() {
        let (farthest, distance) = (first + 1..last)
            .map(|i| (i, distance_to_segment(run[i], run[first], run[last])))
            .fold(
                (first, 0.0),
                |far, near| if near.1 > far.1 { near } else { far },
            );
        if distance > tolerance {
            keep[farthest] = true;
            pending.push((first, farthest));
            pending.push((farthest, last));
        }
    }
    run.iter()
        .zip(keep)
        .filter_map(|(p, keep)| keep.then_some(*p))
        .collect()
}

/// The distance from `p` to the segment from `a` to `b`.
fn distance_to_segment(p: Point3, a: Point3, b: Point3) -> f64 {
    let ab = (b.0 - a.0, b.1 - a.1, b.2 - a.2);
    let ap = (p.0 - a.0, p.1 - a.1, p.2 - a.2);
    let length2 = ab.0 * ab.0 + ab.1 * ab.1 + ab.2 * ab.2;
    let t = if length2 > 0.0 {
        ((ap.0 * ab.0 + ap.1 * ab.1 + ap.2 * ab.2) / length2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let d = (ap.0 - t * ab.0, ap.1 - t * ab.1, ap.2 - t * ab.2);
    (d.0 * d.0 + d.1 * d.1 + d.2 * d.2).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::artists::Target;
    use crate::projection::{Projection3D, Rotation, View};
    use crate::transform::{Rectangle, Transform};

    fn transform() -> Transform {
        Transform {
            rectangle: Rectangle::new(0.0, 0.0, 100.0, 100.0),
            x_limits: (0.0, 10.0),
            y_limits: (0.0, 10.0),
            x_scale: Scale::Linear,
            y_scale: Scale::Linear,
        }
    }

    fn render(line: &Line) -> String {
        let transform = transform();
        let ctx = RenderContext {
            transform: &transform,
            dpi: 72.0,
            projection: None,
            target: Target::Vector,
            id: "test",
        };
        line.render(&ctx).to_string()
    }

    #[test]
    fn joins_points_in_order() {
        let line = Line::new(vec![0.0, 5.0, 10.0], vec![0.0, 10.0, 0.0]);
        let svg = render(&line);
        assert!(svg.contains(r#"d="M0 100L50 0L100 100""#));
        assert!(svg.contains(r#"stroke-width="1.5""#));
        assert!(!svg.contains("stroke-dasharray"));
    }

    #[test]
    fn breaks_at_points_that_cannot_be_shown() {
        let line = Line::new(
            vec![0.0, 1.0, 2.0, 3.0, 4.0, 5.0],
            vec![0.0, 1.0, f64::NAN, 3.0, 4.0, f64::NAN],
        );
        // NOTE: The run of the single point after the first NaN is dropped
        assert!(render(&line).contains(r#"d="M0 100L10 90M30 70L40 60""#));
    }

    #[test]
    fn draws_dashes_and_markers() {
        let mut line = Line::new(vec![1.0, 2.0], vec![1.0, 2.0]);
        line.linestyle(Dash::Dashed)
            .marker(Marker::Square)
            .markerfacecolor("red");
        let svg = render(&line);
        assert!(svg.contains("stroke-dasharray"));
        // NOTE: The line, and the outline the two markers share
        assert_eq!(svg.matches("<path").count(), 2);
        assert_eq!(svg.matches("<use").count(), 2);
        assert!(svg.contains(r##"fill="#ff0000""##));
    }

    #[test]
    fn draws_markers_only_without_a_line_style() {
        let mut line = Line::new(vec![1.0, 2.0], vec![1.0, 2.0]);
        line.format("o".parse().unwrap());
        let svg = render(&line);
        assert_eq!(svg.matches("<use").count(), 2);
        assert!(!svg.contains("stroke-linecap"));
    }

    #[test]
    fn applies_format_strings() {
        let mut line = Line::new(vec![1.0, 2.0], vec![1.0, 2.0]);
        line.format("r:".parse().unwrap());
        let svg = render(&line);
        assert!(svg.contains(r##"stroke="#ff0000""##));
        assert!(svg.contains("stroke-dasharray"));
    }

    #[test]
    fn simplifies_dense_lines_without_moving_them() {
        // NOTE: A straight line of many points is its two ends
        let straight: Vec<(f64, f64)> = (0..1000).map(|i| (i as f64, 2.0 * i as f64)).collect();
        assert_eq!(
            simplify(straight.iter().copied()),
            vec![(0.0, 0.0), (999.0, 1998.0)]
        );

        // NOTE: A zigzag far denser than the pixels keeps its extremes in
        // each column, and its ends
        let zigzag: Vec<(f64, f64)> = (0..10_000)
            .map(|i| (i as f64 / 1000.0, if i % 2 == 0 { 0.0 } else { 10.0 }))
            .collect();
        let simple = simplify(zigzag.iter().copied());
        assert!(simple.len() < 100, "{} points", simple.len());
        assert_eq!(simple.first(), zigzag.first());
        assert_eq!(simple.last(), zigzag.last());
        let (lo, hi) = simple
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
                (lo.min(p.1), hi.max(p.1))
            });
        assert_eq!((lo, hi), (0.0, 10.0));

        // NOTE: Every point of a curve stays within the threshold of the
        // simplified line
        let curve: Vec<(f64, f64)> = (0..2000)
            .map(|i| {
                let t = i as f64 / 100.0;
                (t * 20.0, 50.0 * t.sin())
            })
            .collect();
        let simple = simplify(curve.iter().copied());
        assert!(simple.len() < curve.len() / 2);
        let distance = |p: (f64, f64), a: (f64, f64), b: (f64, f64)| {
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
            ((p.0 - a.0 - t * dx).powi(2) + (p.1 - a.1 - t * dy).powi(2)).sqrt()
        };
        for p in &curve {
            let nearest = simple
                .windows(2)
                .map(|w| distance(*p, w[0], w[1]))
                .fold(f64::INFINITY, f64::min);
            assert!(nearest < 0.12, "{p:?} is {nearest} away");
        }
    }

    #[test]
    fn simplifies_3d_lines_within_the_tolerance() {
        let straight: Vec<Point3> = (0..1000)
            .map(|i| {
                let t = i as f64 / 1000.0;
                (t, 2.0 * t, -t)
            })
            .collect();
        assert_eq!(
            simplify_3d(&straight, 1e-3),
            vec![straight[0], straight[999]]
        );

        let helix: Vec<Point3> = (0..5000)
            .map(|i| {
                let t = i as f64 / 100.0;
                (0.4 * t.cos(), 0.4 * t.sin(), t / 100.0)
            })
            .collect();
        let tolerance = 1e-3;
        let simple = simplify_3d(&helix, tolerance);
        assert!(simple.len() < helix.len() / 4, "{} points", simple.len());
        assert_eq!(simple.first(), helix.first());
        assert_eq!(simple.last(), helix.last());
        for p in &helix {
            let nearest = simple
                .windows(2)
                .map(|w| distance_to_segment(*p, w[0], w[1]))
                .fold(f64::INFINITY, f64::min);
            assert!(nearest <= tolerance, "{p:?} is {nearest} away");
        }
    }

    #[test]
    fn keeps_short_runs() {
        let run: Vec<(f64, f64)> = (0..10).map(|i| (i as f64, 0.0)).collect();
        assert_eq!(simplify(run.iter().copied()), run);
    }

    #[test]
    fn animates_3d_lines() {
        let transform = transform();
        let projection = Projection3D {
            animation: crate::projection::Animation::Smil,
            rectangle: transform.rectangle,
            limits: [(0.0, 1.0); 3],
            scales: [Scale::Linear; 3],
            view: View {
                elevation: 30.0,
                azimuth: -60.0,
                rotation: Some(Rotation {
                    period: 6.0,
                    frames: 4,
                }),
            },
        };
        let ctx = RenderContext {
            transform: &transform,
            dpi: 72.0,
            projection: Some(&projection),
            target: Target::Vector,
            id: "test",
        };
        let line = Line::new_3d(
            vec![0.0, 1.0, 1.0],
            vec![0.0, 0.0, 1.0],
            vec![0.0, 0.5, 1.0],
        );
        let svg = line.render(&ctx).to_string();
        assert_eq!(svg.matches(r#"attributeName="d""#).count(), 1);
        // NOTE: Five frames: four per turn, and back to the first
        let values = svg.split(r#"values=""#).nth(1).unwrap();
        let values = &values[..values.find('"').unwrap()];
        assert_eq!(values.split(';').count(), 5);
        // NOTE: One run, a move and lines to the two other points
        assert!(values.split(';').all(|d| d.matches('m').count() == 1));
    }
}
