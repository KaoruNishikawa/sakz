//! Faces in 3D axes drawn from back to front: boxes, such as the bars of
//! [`Bar3D`](super::Bar3D) and the cells of [`Heatmap3D`](super::Heatmap3D),
//! and the faces of a [`Surface`](super::Surface).

use std::cmp::Ordering;
use std::collections::HashMap;
use std::fmt::Write;

use svg::node::element::Group;
use svg::node::Blob;

use super::{
    paint, px, tidy_runs, write_compact_d, write_paint, Precision, RenderContext, Run, Target,
};
use crate::projection::{Camera, Point3, Projection3D, Turn};
use crate::spin::{self, Cut, Spin};
use crate::style::{Color, Dash};

/// Brightness of the sides of boxes facing along x and y, relative to their
/// tops, so that the faces of a box stand apart.
const SHADE_X: f64 = 0.8;
const SHADE_Y: f64 = 0.65;

/// A box in the unit space of a projection.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Block {
    pub lo: Point3,
    pub hi: Point3,
    pub color: Color,
}

impl Block {
    pub fn center(&self) -> Point3 {
        (
            (self.lo.0 + self.hi.0) / 2.0,
            (self.lo.1 + self.hi.1) / 2.0,
            (self.lo.2 + self.hi.2) / 2.0,
        )
    }
}

/// Draw `blocks` through `projection` into `group`, turning with the view in
/// vector output. `shade` darkens their sides.
///
/// The order is exact for boxes on a grid that do not overlap.
pub(crate) fn render(
    ctx: &RenderContext,
    projection: &Projection3D,
    blocks: &[Block],
    shade: bool,
    group: Group,
) -> Group {
    render_faces(
        ctx,
        projection,
        &|facing| faces(blocks, facing, shade),
        group,
    )
}

/// Draw the faces `seen` from each [`Facing`], in order, through
/// `projection` into `group`, turning with the view in vector output.
///
/// The faces seen, and their order, may change only with the facing.
pub(crate) fn render_faces(
    ctx: &RenderContext,
    projection: &Projection3D,
    seen: &dyn Fn(Facing) -> Vec<Face>,
    group: Group,
) -> Group {
    match (ctx.target, projection.turn(), projection.spin()) {
        (Target::Vector, Some(turn), _) => render_turning(projection, &turn, seen, group),
        (Target::Vector, None, Some(spin)) => {
            render_spinning(ctx, projection, &spin, seen, spin::restyle(group))
        }
        _ => render_still(projection, seen, group),
    }
}

/// A face in the unit space, or lines on one.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Face {
    /// Runs of corners. A run whose edges are drawn ends where it starts.
    pub runs: Vec<Vec<Point3>>,
    pub color: Color,
    pub paint: Paint,
}

/// How a [`Face`] is painted with its color.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Paint {
    /// Filled, with the stroke of the group it is in.
    Fill,
    /// Filled, and outlined in its color with the width of the stroke of
    /// the group it is in, which closes the faint gaps anti-aliasing leaves
    /// where faces meet. Only for opaque faces.
    Sealed,
    /// The runs drawn as lines, not filled.
    Line {
        /// In pixels.
        width: f64,
        dash: Dash,
    },
}

/// A group that draws the edges of the faces in it in `edge`, `linewidth`
/// points wide, if there is a color.
pub(crate) fn edge_group(ctx: &RenderContext, edge: Option<Color>, linewidth: f64) -> Group {
    let group = Group::new();
    match edge.filter(|_| linewidth > 0.0) {
        Some(edge) => paint(group, "stroke", edge)
            .set("stroke-width", px(ctx.points_to_pixels(linewidth)))
            .set("stroke-linejoin", "round"),
        None => group,
    }
}

/// The faces as seen in the first frame.
fn render_still(
    projection: &Projection3D,
    seen: &dyn Fn(Facing) -> Vec<Face>,
    group: Group,
) -> Group {
    let facing = Facing::at(projection.view.azimuth, projection.view.elevation);
    let camera = projection.camera();
    let mut out = String::new();
    for face in seen(facing) {
        write_face(&mut out, Some(&camera), &face, |_, _| {});
    }
    group.add(Blob::new(out))
}

/// The faces turning with the view. Which faces are seen, and the order they
/// are drawn in, change only when the view turns past an axis, so there is a
/// group of faces for each of the four quarters of the turn, shown only while
/// the view is in it.
fn render_turning(
    projection: &Projection3D,
    turn: &Turn,
    seen: &dyn Fn(Facing) -> Vec<Face>,
    mut group: Group,
) -> Group {
    let frames = turn.frames();
    let camera = projection.camera();
    let elevation = projection.view.elevation;
    // NOTE: What is seen between a frame and the next, from the middle
    let facings: Vec<Facing> = (0..frames)
        .map(|k| Facing::at(turn.azimuth_at(k as f64 + 0.5), elevation))
        .collect();
    let mut distinct: Vec<Facing> = Vec::new();
    for facing in &facings {
        if !distinct.contains(facing) {
            distinct.push(*facing);
        }
    }

    for facing in distinct {
        let visible: Vec<bool> = facings.iter().map(|f| *f == facing).collect();
        // NOTE: The faces only need to move right while they are seen, and
        // need no place before the first frame they are seen in
        let moving = turn.frames_seen(&visible);
        let mut out = String::new();
        for face in seen(facing) {
            let still = visible[0].then_some(&camera);
            write_face(&mut out, still, &face, |out, runs| {
                turn.write_polyline(out, runs, &moving);
            });
        }
        group = group.add(
            Group::new()
                .set("visibility", if visible[0] { "visible" } else { "hidden" })
                .add(turn.visibility(&visible))
                .add(Blob::new(out)),
        );
    }
    group
}

/// The faces turning with the view, drawn with CSS: as with SMIL, there is
/// a group of faces for each quarter of the turn, shown only while the view
/// is in it. A face seen in more than one quarter is written once, and
/// shown in each with `<use>`.
fn render_spinning(
    ctx: &RenderContext,
    projection: &Projection3D,
    spin: &Spin,
    seen: &dyn Fn(Facing) -> Vec<Face>,
    mut group: Group,
) -> Group {
    let elevation = projection.view.elevation;
    let mut facings: Vec<(Facing, Vec<usize>)> = Vec::new();
    for (q, azimuth) in Spin::quarters().into_iter().enumerate() {
        let facing = Facing::at(azimuth, elevation);
        match facings.iter_mut().find(|(f, _)| *f == facing) {
            Some((_, quarters)) => quarters.push(q),
            None => facings.push((facing, vec![q])),
        }
    }
    let shown: Vec<Vec<String>> = facings
        .iter()
        .map(|(facing, _)| {
            seen(*facing)
                .iter()
                .map(|face| spinning_face(spin, face))
                .collect()
        })
        .collect();
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for markup in shown.iter().flatten() {
        *counts.entry(markup).or_default() += 1;
    }

    // NOTE: Ids in the order the faces are first seen, so that the output
    // is the same every time
    let mut ids: HashMap<&str, String> = HashMap::new();
    let mut defs = String::new();
    for markup in shown.iter().flatten() {
        if counts[markup.as_str()] < 2 || ids.contains_key(markup.as_str()) {
            continue;
        }
        let id = format!("{}-{}", ctx.id, spin::base36(ids.len()));
        match markup.strip_prefix("<path") {
            Some(rest) if markup.matches("<path").count() == 1 => {
                write!(defs, r#"<path id="{id}"{rest}"#)
            }
            _ => write!(defs, r#"<g id="{id}">{markup}</g>"#),
        }
        .expect("writing to a String");
        ids.insert(markup, id);
    }
    if !defs.is_empty() {
        group = group.add(Blob::new(format!("<defs>{defs}</defs>")));
    }
    for ((_, quarters), markups) in facings.iter().zip(&shown) {
        let mut out = String::new();
        for markup in markups {
            match ids.get(markup.as_str()) {
                Some(id) => write!(out, r##"<use href="#{id}"/>"##).expect("writing to a String"),
                None => out.push_str(markup),
            }
        }
        let mut quarter = Group::new();
        if let Some(style) = Spin::shown_in(quarters) {
            quarter = quarter.set("style", style);
        }
        group = group.add(quarter.add(Blob::new(out)));
    }
    group
}

/// `face` as markup turning with the view through `spin`: a path for each
/// flat piece of it.
fn spinning_face(spin: &Spin, face: &Face) -> String {
    let line = matches!(face.paint, Paint::Line { .. });
    let runs = tidy_runs(&face.runs, line);
    let style = match face.paint {
        Paint::Line { width, dash } => spin::stroke_style(width, dash.dasharray(width).as_deref()),
        _ => String::new(),
    };
    let mut out = String::new();
    let cut = match face.paint {
        Paint::Fill => Cut::Fill,
        Paint::Sealed => Cut::Sealed,
        Paint::Line { .. } => Cut::Lines,
    };
    for (plane, runs) in spin.pieces(&runs, cut) {
        out.push_str("<path");
        let seal = (face.paint == Paint::Sealed).then_some(face.color);
        spin.write_shape(&mut out, &plane, &runs, &style, seal);
        match face.paint {
            Paint::Fill => write_paint(&mut out, "fill", face.color),
            Paint::Sealed => {}
            Paint::Line { .. } => {
                out.push_str(r#" fill="none""#);
                write_paint(&mut out, "stroke", face.color);
            }
        }
        out.push_str("/>");
    }
    out
}

/// The visible faces of every block from `facing`, from back to front, as
/// closed runs of corners in the unit space, with their colors.
fn faces(blocks: &[Block], facing: Facing, shade: bool) -> Vec<Face> {
    let mut order: Vec<&Block> = blocks.iter().collect();
    order.sort_by(|a, b| facing.compare(a, b));
    order
        .into_iter()
        .flat_map(|block| {
            let shade = |f: f64| {
                if shade {
                    shaded(block.color, f)
                } else {
                    block.color
                }
            };
            facing
                .faces(block)
                .into_iter()
                .zip([shade(SHADE_X), shade(SHADE_Y), block.color])
                .map(|(corners, color)| Face {
                    runs: vec![corners],
                    color,
                    paint: Paint::Fill,
                })
        })
        .collect()
}

/// Write `face` as seen by `camera`, as markup, or with no place without
/// one; `animation` writes the elements animating it, given its runs.
fn write_face(
    out: &mut String,
    camera: Option<&Camera>,
    face: &Face,
    animation: impl FnOnce(&mut String, &[Run<Point3>]),
) {
    // NOTE: Runs of lines may go on from one another, but runs of a fill
    // are each closed on their own
    let runs = tidy_runs(&face.runs, matches!(face.paint, Paint::Line { .. }));
    out.push_str("<path");
    if let Some(camera) = camera {
        out.push_str(r#" d=""#);
        write_compact_d(
            out,
            runs.iter()
                .map(|run| (run.closed, run.points.iter().map(|u| camera.project(*u)))),
            Precision::Hundredths,
        );
        out.push('"');
    }
    match face.paint {
        Paint::Fill => write_paint(out, "fill", face.color),
        Paint::Sealed => {
            write_paint(out, "fill", face.color);
            write_paint(out, "stroke", face.color);
        }
        Paint::Line { width, dash } => {
            out.push_str(r#" fill="none""#);
            write_paint(out, "stroke", face.color);
            write!(out, r#" stroke-width="{}""#, px(width)).expect("writing to a String");
            if let Some(dasharray) = dash.dasharray(width) {
                write!(out, r#" stroke-dasharray="{dasharray}""#).expect("writing to a String");
            }
        }
    }
    out.push('>');
    animation(out, &runs);
    out.push_str("</path>");
}

/// Which side of the unit box the viewer is on along each axis: `true` for
/// the high side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Facing {
    pub(crate) x: bool,
    pub(crate) y: bool,
    pub(crate) z: bool,
}

impl Facing {
    fn at(azimuth: f64, elevation: f64) -> Self {
        let (sin_a, cos_a) = azimuth.to_radians().sin_cos();
        let (sin_e, cos_e) = elevation.to_radians().sin_cos();
        Self {
            x: cos_a * cos_e > 0.0,
            y: sin_a * cos_e > 0.0,
            z: sin_e > 0.0,
        }
    }

    /// Which of two blocks is drawn first: the farther one.
    ///
    /// Blocks of a grid in different columns are apart along x, so the one
    /// on the viewer's side along x is in front, whatever their rows and
    /// layers; blocks in the same column are apart along y, and those in the
    /// same column and row along z.
    fn compare(&self, a: &Block, b: &Block) -> Ordering {
        let toward = |v: f64, high: bool| if high { v } else { -v };
        let (a, b) = (a.center(), b.center());
        toward(a.0, self.x)
            .total_cmp(&toward(b.0, self.x))
            .then(toward(a.1, self.y).total_cmp(&toward(b.1, self.y)))
            .then(toward(a.2, self.z).total_cmp(&toward(b.2, self.z)))
    }

    /// The three faces of `block` the viewer sees: along x, along y and the
    /// top or bottom, each a closed run of corners.
    fn faces(&self, block: &Block) -> [Vec<Point3>; 3] {
        let (lo, hi) = (block.lo, block.hi);
        let pick = |high: bool, l: f64, h: f64| if high { h } else { l };
        let x = pick(self.x, lo.0, hi.0);
        let y = pick(self.y, lo.1, hi.1);
        let z = pick(self.z, lo.2, hi.2);
        let close = |corners: [Point3; 4]| {
            let mut run = corners.to_vec();
            run.push(corners[0]);
            run
        };
        [
            close([
                (x, lo.1, lo.2),
                (x, hi.1, lo.2),
                (x, hi.1, hi.2),
                (x, lo.1, hi.2),
            ]),
            close([
                (lo.0, y, lo.2),
                (hi.0, y, lo.2),
                (hi.0, y, hi.2),
                (lo.0, y, hi.2),
            ]),
            close([
                (lo.0, lo.1, z),
                (hi.0, lo.1, z),
                (hi.0, hi.1, z),
                (lo.0, hi.1, z),
            ]),
        ]
    }
}

/// `color` with its red, green and blue scaled by `factor`.
pub(crate) fn shaded(color: Color, factor: f64) -> Color {
    Color::rgba(
        color.r * factor,
        color.g * factor,
        color.b * factor,
        color.a,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order(facing: Facing, starts: &[Point3]) -> Vec<Point3> {
        let blocks: Vec<Block> = starts
            .iter()
            .map(|&(x, y, z)| Block {
                lo: (x, y, z),
                hi: (x + 0.5, y + 0.5, z + 0.5),
                color: Color::BLACK,
            })
            .collect();
        let mut order: Vec<&Block> = blocks.iter().collect();
        order.sort_by(|a, b| facing.compare(a, b));
        order.iter().map(|b| b.lo).collect()
    }

    #[test]
    fn draws_farther_blocks_first() {
        // NOTE: From the default view, at azimuth -60, the viewer is on the
        // high side of x and the low side of y
        let facing = Facing::at(-60.0, 30.0);
        assert_eq!(
            facing,
            Facing {
                x: true,
                y: false,
                z: true
            }
        );
        let starts = [
            (0.0, 0.0, 0.0),
            (1.0, 0.0, 0.0),
            (0.0, 1.0, 0.0),
            (1.0, 1.0, 0.0),
        ];
        assert_eq!(
            order(facing, &starts),
            [
                (0.0, 1.0, 0.0),
                (0.0, 0.0, 0.0),
                (1.0, 1.0, 0.0),
                (1.0, 0.0, 0.0)
            ]
        );
    }

    #[test]
    fn draws_lower_layers_first_from_above() {
        let above = Facing::at(-60.0, 30.0);
        let below = Facing::at(-60.0, -30.0);
        let starts = [(0.0, 0.0, 1.0), (0.0, 0.0, 0.0)];
        assert_eq!(order(above, &starts), [(0.0, 0.0, 0.0), (0.0, 0.0, 1.0)]);
        assert_eq!(order(below, &starts), [(0.0, 0.0, 1.0), (0.0, 0.0, 0.0)]);
    }
}
