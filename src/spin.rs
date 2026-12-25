//! 3D axes turning with CSS animation: the axes animate one angle, and every
//! shape works out its own place from it.
//!
//! Seen orthographically, a flat shape turning with the view is the same
//! shape under a 2D transform that depends only on the angle. So a shape is
//! written once, in pixels on its plane, with a CSS `transform` computing
//! that transform from the sine and cosine of the angle, and a point, as a
//! marker or a label, moves with a CSS `translate` computed alike. Shapes
//! that are not flat, as the faces of a curved surface and 3D lines, are cut
//! into flat pieces.

use std::fmt::Write;

use svg::node::element::Group;

use crate::artists::{write_compact_d, Precision, Run};
use crate::projection::{Camera, Point3};
use crate::style::Color;

/// How finely places on planes, in pixels, are written.
const PLACE: Precision = Precision::Tenths;

/// How many pixels shapes may bend out of a plane and still be drawn flat
/// on it, as [`Spin::pieces`] cuts them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Cut {
    /// Lines, cut into runs on planes, bending less than a tenth of a pixel.
    Lines,
    /// Outlines of filled shapes, cut into triangles, bending less than a
    /// tenth of a pixel: what overlaps where they meet shows through those
    /// that are not opaque.
    Fill,
    /// Outlines of faces sealed together with outlines a pixel wide, which
    /// cover the gaps of faces bending less than [`SEALED`].
    Sealed,
}

/// Pixels a shape bends at most out of its plane, drawn flat.
const FLAT: f64 = 0.1;

/// Pixels a sealed face bends at most out of its plane, drawn flat: the
/// gap that leaves between faces is less than their outlines cover.
const SEALED: f64 = 0.4;

/// The class of the group of turning axes, which holds the custom
/// properties of [`Spin::style`].
pub(crate) const AXES_CLASS: &str = "szv";

/// The style sheet of a document with axes turning with CSS.
///
/// It is the same for every figure, as what differs between axes is in the
/// custom properties of their groups, and what differs between shapes in
/// their own: figures shown on one page, as in a notebook, can share it.
/// The root of the document is to hold [`root_style`].
///
/// The axes animate `--szu` from 0 to 1 over a turn, from which they work
/// out the sine `--szs` and cosine `--szc` of the azimuth, as registered
/// numbers, so that every shape inherits them worked out. Browsers work out
/// again the style of every shape whose inherited values change, which
/// takes most of the time of a frame, so a group shown in some quarter
/// turns only, of class `szq`, holds its angle still outside them: it runs
/// the same animation, with `--szu` not inherited, from where the view
/// enters its quarters, `--szg` of a turn, for `--szh` of a turn, and its
/// shapes are worked out again only while it is shown. Shared shapes in
/// `<defs>` hold still, as only their copies are seen. A shape on a
/// plane across x, y or z has class `szx`, `szy` or `szz`; its plane is
/// where that coordinate is `--zk + --za * u + --zb * v`, in pixels, for
/// the coordinates `(u, v)` of its path, the two others in order. A point
/// has class `szp`, and is at `(--zp, --zq, --zr)`, in pixels from the
/// center of the box. Its axes are centered at `(--szx, --szy)`, seen from
/// `--sze` and `--szf`, the sine and cosine of the elevation.
///
/// Shapes are scaled unevenly, so their outlines are not scaled with them,
/// and are `--zl` pixels of the picture wide instead, through `--szw`,
/// worked out once by the axes, as a registered length, from `--szr` of the
/// root. That is measured against the root, of class `szo`, as a size
/// container in a page; as a document of its own, as an image, the root is
/// no container, which WebKit would lay out at a default size, and is
/// measured against its viewport, which is the image.
/// Outlines so drawn need their transform undone, which browsers fail at as
/// it nearly flattens a shape, seen edge on, so a shape has no outline while
/// the determinant of its transform is that small: for a few milliseconds
/// as it turns past, while it has no area to show. A
/// shape of class `szs` is filled and outlined in its color `--zc`, which
/// seals faces together.
pub(crate) const STYLE: &str = concat!(
    r#"@property --szu{syntax:"<number>";inherits:false;initial-value:0}"#,
    r#"@property --szs{syntax:"<number>";inherits:true;initial-value:0}"#,
    r#"@property --szc{syntax:"<number>";inherits:true;initial-value:1}"#,
    r#"@property --szw{syntax:"<length>";inherits:true;initial-value:1px}"#,
    ".szo:not(:root){container-type:size}",
    "@keyframes szturn{to{--szu:1}}",
    ".szv,.szq{animation:szturn var(--szt) linear infinite}",
    ".szv{--szw:var(--szr,1px);",
    "--szs:sin(var(--sz0) + var(--szu)*var(--szd));",
    "--szc:cos(var(--sz0) + var(--szu)*var(--szd))}",
    ".szq{--szs:sin(var(--sz0) + (var(--szg) + clamp(0,mod(var(--szu) - var(--szg),1),var(--szh)))*var(--szd));",
    "--szc:cos(var(--sz0) + (var(--szg) + clamp(0,mod(var(--szu) - var(--szg),1),var(--szh)))*var(--szd));",
    "opacity:clamp(0,(var(--szh) - mod(var(--szu) - var(--szg),1))*1e9,1)}",
    ".szv defs{--szs:0;--szc:1}",
    ".szx,.szy,.szz{vector-effect:non-scaling-stroke}",
    ".szx{stroke-width:calc(var(--zl,1)*var(--szw)*clamp(0,(abs(",
    "var(--sze)*var(--zb,0) - var(--szf)*(var(--szc) - var(--szs)*var(--za,0))",
    ") - 1e-3)*1e9,1))}",
    ".szy{stroke-width:calc(var(--zl,1)*var(--szw)*clamp(0,(abs(",
    "var(--szf)*(var(--szs) - var(--szc)*var(--za,0)) - var(--sze)*var(--zb,0)",
    ") - 1e-3)*1e9,1))}",
    ".szz{stroke-width:calc(var(--zl,1)*var(--szw)*clamp(0,(abs(",
    "var(--szf)*(var(--szs)*var(--zb,0) + var(--szc)*var(--za,0)) - var(--sze)",
    ") - 1e-3)*1e9,1))}",
    ".szs{fill:var(--zc);stroke:var(--zc)}",
    ".szx{transform:matrix(",
    "calc(var(--szc) - var(--szs)*var(--za,0)),",
    "calc(var(--sze)*(var(--szc)*var(--za,0) + var(--szs))),",
    "calc(-1*var(--szs)*var(--zb,0)),",
    "calc(var(--sze)*var(--szc)*var(--zb,0) - var(--szf)),",
    "calc(var(--szx) - var(--szs)*var(--zk,0)),",
    "calc(var(--szy) + var(--sze)*var(--szc)*var(--zk,0)))}",
    ".szy{transform:matrix(",
    "calc(var(--szc)*var(--za,0) - var(--szs)),",
    "calc(var(--sze)*(var(--szc) + var(--szs)*var(--za,0))),",
    "calc(var(--szc)*var(--zb,0)),",
    "calc(var(--sze)*var(--szs)*var(--zb,0) - var(--szf)),",
    "calc(var(--szx) + var(--szc)*var(--zk,0)),",
    "calc(var(--szy) + var(--sze)*var(--szs)*var(--zk,0)))}",
    ".szz{transform:matrix(",
    "calc(-1*var(--szs)),",
    "calc(var(--sze)*var(--szc) - var(--szf)*var(--za,0)),",
    "var(--szc),",
    "calc(var(--sze)*var(--szs) - var(--szf)*var(--zb,0)),",
    "var(--szx),",
    "calc(var(--szy) - var(--szf)*var(--zk,0)))}",
    ".szp{translate:",
    "calc((var(--szx) + var(--zq,0)*var(--szc) - var(--zp,0)*var(--szs))*1px) ",
    "calc((var(--szy) + var(--sze)*(var(--zp,0)*var(--szc) + var(--zq,0)*var(--szs))",
    " - var(--szf)*var(--zr,0))*1px)}",
);

/// The class of the root of a document with axes turning with CSS.
const ROOT_CLASS: &str = "szo";

/// The style of the root of a document `width` pixels wide with axes
/// turning with CSS: its width is what a pixel of it is measured against,
/// wherever it is shown and however large.
pub(crate) fn root_style(width: f64) -> String {
    format!("--szr:calc(100cqw/{})", short(width, 2))
}

/// The start of the ids of the axes of a figure while it is drawn, which
/// [`finish`] makes unique.
pub(crate) const ID_PREFIX: &str = "sakzfigure";

/// The SVG document `svg`, `width` pixels wide and drawn with ids starting
/// with [`ID_PREFIX`], finished for axes turning with CSS, if it has any:
/// with the style sheet, and ids starting with a hash of the document, so
/// that they stay unique among figures shown on one page.
pub(crate) fn finish(svg: String, width: f64) -> String {
    let turning = svg.contains(&format!(r#"class="{AXES_CLASS}""#));
    let start = if turning {
        // NOTE: FNV-1a
        let hash = svg.bytes().fold(0xcbf29ce484222325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
        });
        format!("s{}", base36((hash % 36u64.pow(5)) as usize))
    } else {
        "axes".to_string()
    };
    let svg = svg
        .replace(&format!(r#"id="{ID_PREFIX}"#), &format!(r#"id="{start}"#))
        .replace(&format!("#{ID_PREFIX}"), &format!("#{start}"));
    if !turning {
        return svg;
    }
    let Some(open) = svg.find("<svg") else {
        return svg;
    };
    let Some(end) = svg[open..].find('>').map(|end| open + end) else {
        return svg;
    };
    format!(
        r#"{} class="{ROOT_CLASS}" style="{}"><style><![CDATA[{STYLE}]]></style>{}"#,
        &svg[..end],
        root_style(width),
        &svg[end + 1..]
    )
}

/// The classes of shapes on a plane across x, y and z.
const PLANE_CLASSES: [&str; 3] = ["szx", "szy", "szz"];

/// A turn of 3D axes drawn with CSS.
pub(crate) struct Spin {
    /// The camera of the first frame.
    camera: Camera,
    /// Azimuth of the first frame.
    azimuth: f64,
    /// Degrees turned per turn, signed as the turn goes.
    degrees: f64,
    /// Seconds per turn.
    period: f64,
}

impl Spin {
    pub(crate) fn new(camera: Camera, azimuth: f64, degrees: f64, period: f64) -> Self {
        Self {
            camera,
            azimuth,
            degrees,
            period,
        }
    }

    /// The custom properties of the group of the axes, which has class
    /// [`AXES_CLASS`].
    pub(crate) fn style(&self) -> String {
        let camera = &self.camera;
        format!(
            "--szt:{}s;--sz0:{}deg;--szd:{}deg;--szx:{};--szy:{};--sze:{};--szf:{}",
            short(self.period, 6),
            short(self.azimuth, 6),
            short(self.degrees, 6),
            short(camera.center.0, 2),
            short(camera.center.1, 2),
            short(camera.sin_e, 6),
            short(camera.cos_e, 6),
        )
    }

    /// The azimuths in the middle of each quarter turn between the axes,
    /// from where the azimuth is 0: which faces are seen, their order, and
    /// the edges that carry the axes change only from one to the next.
    pub(crate) fn quarters() -> [f64; 4] {
        [45.0, 135.0, 225.0, 315.0]
    }

    /// `markup` in a group shown only while the view is in the quarter
    /// turns numbered `quarters`, as in [`Spin::quarters`]: a group of class
    /// `szq` for each run of them next to each other.
    pub(crate) fn shown_in(&self, quarters: &[usize], markup: &str) -> Group {
        let mut groups: Vec<Group> = self
            .windows(quarters)
            .into_iter()
            .map(|(start, turns)| {
                let shown = Group::new().add(svg::node::Blob::new(markup));
                match turns {
                    None => shown,
                    Some(turns) => shown.set("class", "szq").set(
                        "style",
                        format!("--szg:{};--szh:{}", short(start, 6), short(turns, 6)),
                    ),
                }
            })
            .collect();
        match groups.len() {
            1 => groups.remove(0),
            _ => groups.into_iter().fold(Group::new(), Group::add),
        }
    }

    /// Where the view enters each run of the quarter turns `quarters` next to
    /// each other, as the part of the turn from the first frame, and the
    /// part of the turn it stays in them for, or `None` if that is all of it.
    fn windows(&self, quarters: &[usize]) -> Vec<(f64, Option<f64>)> {
        // NOTE: Each quarter is moved on by SHIFT and widened by OVERLAP on
        // each side, so that the view on an axis is in the quarter before
        // it, as `Facing::at` has it, and always in one, however the time is
        // rounded.
        const SHIFT: f64 = 0.01;
        const OVERLAP: f64 = 0.005;
        if (0..4).all(|q| quarters.contains(&q)) {
            return vec![(0.0, None)];
        }
        let mut windows = Vec::new();
        for &first in quarters {
            if quarters.contains(&((first + 3) % 4)) {
                continue;
            }
            let count = (1..4)
                .take_while(|n| quarters.contains(&((first + n) % 4)))
                .count()
                + 1;
            let low = Self::quarters()[first] - 45.0 - OVERLAP + SHIFT;
            let high = low + 90.0 * count as f64 + 2.0 * OVERLAP;
            let enter = if self.degrees > 0.0 { low } else { high };
            let start = ((enter - self.azimuth) / self.degrees).rem_euclid(1.0);
            windows.push((start, Some((high - low) / self.degrees.abs())));
        }
        windows
    }

    /// Pixels on screen per box unit.
    fn zoom(&self) -> f64 {
        self.camera.zoom()
    }

    /// The plane through `points`, if they lie on one, as far as can be
    /// seen when they bend `tolerance` pixels out of it at most.
    fn flat(&self, points: &[Point3], tolerance: f64) -> Option<Plane> {
        Plane::through(points)
            .filter(|(_, off)| off * self.zoom() <= tolerance)
            .map(|(plane, _)| plane)
    }

    /// `runs` cut into pieces that lie flat, each with its plane, in order,
    /// as `cut` says. Outlines of filled shapes are cut into triangles from
    /// their first corner, and runs of lines into runs that lie flat.
    pub(crate) fn pieces(&self, runs: &[Run<Point3>], cut: Cut) -> Vec<(Plane, Vec<Run<Point3>>)> {
        let (fill, tolerance) = match cut {
            Cut::Lines => (false, FLAT),
            Cut::Fill => (true, FLAT),
            Cut::Sealed => (true, SEALED),
        };
        let all: Vec<Point3> = runs.iter().flat_map(|run| run.points.clone()).collect();
        if let Some(plane) = self.flat(&all, tolerance) {
            return vec![(plane, runs.to_vec())];
        }
        let mut pieces = Vec::new();
        for run in runs {
            if let Some(plane) = self.flat(&run.points, tolerance) {
                pieces.push((plane, vec![run.clone()]));
            } else if fill {
                let mut corners = run.points.as_slice();
                if corners.len() > 1 && corners.first() == corners.last() {
                    corners = &corners[..corners.len() - 1];
                }
                for pair in corners[1..].windows(2) {
                    let triangle = vec![corners[0], pair[0], pair[1]];
                    let (plane, _) = Plane::through(&triangle).expect("a triangle has corners");
                    let run = Run {
                        points: triangle,
                        closed: true,
                    };
                    pieces.push((plane, vec![run]));
                }
            } else {
                let mut points = run.points.clone();
                if run.closed {
                    points.push(points[0]);
                }
                let mut start = 0;
                while start + 1 < points.len() {
                    let mut end = start + 1;
                    while end + 1 < points.len()
                        && self.flat(&points[start..=end + 1], tolerance).is_some()
                    {
                        end += 1;
                    }
                    let segment = &points[start..=end];
                    let (plane, _) = Plane::through(segment).expect("a segment has points");
                    let run = Run {
                        points: segment.to_vec(),
                        closed: false,
                    };
                    pieces.push((plane, vec![run]));
                    start = end;
                }
            }
        }
        pieces
    }

    /// Write the class, style and `d` of a path drawing `runs`, which lie
    /// on `plane`, with `style` added to its own, as from [`stroke_style`],
    /// and sealed in `seal`, if any, as faces of class `szs` are.
    pub(crate) fn write_shape(
        &self,
        out: &mut String,
        plane: &Plane,
        runs: &[Run<Point3>],
        style: &str,
        seal: Option<Color>,
    ) {
        let zoom = self.zoom();
        let class = PLANE_CLASSES[plane.axis];
        match seal {
            Some(_) => write!(out, r#" class="{class} szs""#),
            None => write!(out, r#" class="{class}""#),
        }
        .expect("writing to a String");
        let mut properties = Vec::new();
        let k = short(plane.k * zoom, PLACE.decimals());
        if k != "0" {
            properties.push(format!("--zk:{k}"));
        }
        for (name, slope) in [("za", plane.a), ("zb", plane.b)] {
            let slope = short(slope, 3);
            if slope != "0" {
                properties.push(format!("--{name}:{slope}"));
            }
        }
        if !style.is_empty() {
            properties.push(style.to_string());
        }
        if let Some(color) = seal {
            properties.push(format!("--zc:{}", color.to_hex_rgb()));
        }
        if !properties.is_empty() {
            write!(out, r#" style="{}""#, properties.join(";")).expect("writing to a String");
        }
        out.push_str(r#" d=""#);
        write_compact_d(
            out,
            runs.iter().map(|run| {
                (
                    run.closed,
                    run.points.iter().map(|p| {
                        let (u, v) = plane.on(*p);
                        (u * zoom, v * zoom)
                    }),
                )
            }),
            PLACE,
        );
        out.push('"');
    }

    /// The class and style of an element drawn around the origin, moving it
    /// to the point `u` of the unit box.
    pub(crate) fn point(&self, (x, y, z): Point3) -> (&'static str, String) {
        let zoom = self.zoom();
        let mut properties = Vec::new();
        for (name, v) in [("zp", x), ("zq", y), ("zr", z)] {
            let v = short(v * zoom, PLACE.decimals());
            if v != "0" {
                properties.push(format!("--{name}:{v}"));
            }
        }
        ("szp", properties.join(";"))
    }

    /// Write the class and style of [`Spin::point`].
    pub(crate) fn write_point(&self, out: &mut String, u: Point3) {
        let (class, style) = self.point(u);
        write!(out, r#" class="{class}""#).expect("writing to a String");
        if !style.is_empty() {
            write!(out, r#" style="{style}""#).expect("writing to a String");
        }
    }
}

/// The style of the outlines of shapes on planes, `width` pixels wide and
/// dashed as `dasharray`, in pixels, if any.
pub(crate) fn stroke_style(width: f64, dasharray: Option<&str>) -> String {
    let mut style = format!("--zl:{}", short(width, 2));
    if let Some(dasharray) = dasharray {
        let lengths: Vec<String> = dasharray
            .split([',', ' '])
            .filter(|length| !length.is_empty())
            .map(|length| format!("calc({length}*var(--szw))"))
            .collect();
        write!(style, ";stroke-dasharray:{}", lengths.join(" ")).expect("writing to a String");
    }
    style
}

/// `group` with the width and dashes of its outlines set for shapes on
/// planes, as [`stroke_style`] does, in place of its attributes.
pub(crate) fn restyle(mut group: Group) -> Group {
    let attributes = group.get_attributes_mut();
    let width = attributes.remove("stroke-width");
    let dasharray = attributes.remove("stroke-dasharray");
    match width {
        Some(width) => {
            let width: f64 = width.to_string().parse().unwrap_or(1.0);
            let dasharray = dasharray.map(|d| d.to_string());
            group.set("style", stroke_style(width, dasharray.as_deref()))
        }
        None => group,
    }
}

/// A plane, where coordinate `axis` of the unit box is `k + a * u + b * v`
/// for the two other coordinates `(u, v)`, in order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Plane {
    axis: usize,
    k: f64,
    a: f64,
    b: f64,
}

impl Plane {
    /// The coordinates other than `axis`, in order.
    fn across(axis: usize) -> (usize, usize) {
        match axis {
            0 => (1, 2),
            1 => (0, 2),
            _ => (0, 1),
        }
    }

    /// Where on the plane, in its coordinates, `p` is seen.
    fn on(&self, (x, y, z): Point3) -> (f64, f64) {
        let p = [x, y, z];
        let (u, v) = Self::across(self.axis);
        (p[u], p[v])
    }

    /// The plane best through `points`, with how far the farthest of them
    /// is off it along its axis, or `None` without points.
    ///
    /// It is solved for the coordinate it is most across, so that its
    /// slopes are at most 1 in size; points on a line lie on a plane across
    /// the coordinate the line runs least along.
    fn through(points: &[Point3]) -> Option<(Self, f64)> {
        if points.is_empty() {
            return None;
        }
        let count = points.len() as f64;
        let sum = points
            .iter()
            .fold([0.0; 3], |s, p| [s[0] + p.0, s[1] + p.1, s[2] + p.2]);
        let center = [sum[0] / count, sum[1] / count, sum[2] / count];
        let from_center = |p: &Point3| [p.0 - center[0], p.1 - center[1], p.2 - center[2]];
        let far = points
            .iter()
            .map(from_center)
            .max_by(|a, b| length2(*a).total_cmp(&length2(*b)))
            .unwrap_or([0.0; 3]);
        let normal = if length2(far) == 0.0 {
            [0.0, 0.0, 1.0]
        } else {
            let widest = points
                .iter()
                .map(|p| cross(far, from_center(p)))
                .max_by(|a, b| length2(*a).total_cmp(&length2(*b)))
                .unwrap_or([0.0; 3]);
            if length2(widest) > 1e-18 * length2(far) * length2(far) {
                widest
            } else {
                let least = (0..3)
                    .min_by(|&i, &j| far[i].abs().total_cmp(&far[j].abs()))
                    .unwrap_or(2);
                let mut along = [0.0; 3];
                along[least] = 1.0;
                cross(far, along)
            }
        };
        let axis = (0..3)
            .max_by(|&i, &j| normal[i].abs().total_cmp(&normal[j].abs()))
            .unwrap_or(2);
        let (u, v) = Self::across(axis);
        let plane = Self {
            axis,
            k: (normal[0] * center[0] + normal[1] * center[1] + normal[2] * center[2])
                / normal[axis],
            a: -normal[u] / normal[axis],
            b: -normal[v] / normal[axis],
        };
        let off = points
            .iter()
            .map(|&(x, y, z)| {
                let p = [x, y, z];
                (p[axis] - (plane.k + plane.a * p[u] + plane.b * p[v])).abs()
            })
            .fold(0.0, f64::max);
        Some((plane, off))
    }
}

/// `n` in base 36, for short ids.
pub(crate) fn base36(mut n: usize) -> String {
    let digits = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut out = Vec::new();
    loop {
        out.push(digits[n % 36]);
        n /= 36;
        if n == 0 {
            break;
        }
    }
    out.reverse();
    String::from_utf8(out).expect("digits are ASCII")
}

fn length2(v: [f64; 3]) -> f64 {
    v[0] * v[0] + v[1] * v[1] + v[2] * v[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// `v` written to `decimals` decimals, without trailing zeros, nor the zero
/// before the point: as `12.5`, `-.25` or `0`.
pub(crate) fn short(v: f64, decimals: usize) -> String {
    let text = format!("{v:.decimals$}");
    let text = if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.')
    } else {
        &text
    };
    match text {
        "-0" | "" => "0".to_string(),
        _ => match text.strip_prefix("-0.") {
            Some(rest) => format!("-.{rest}"),
            None => match text.strip_prefix("0.") {
                Some(rest) => format!(".{rest}"),
                None => text.to_string(),
            },
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_numbers_short() {
        assert_eq!(short(12.5, 2), "12.5");
        assert_eq!(short(-0.25, 2), "-.25");
        assert_eq!(short(0.5, 1), ".5");
        assert_eq!(short(-0.001, 2), "0");
        assert_eq!(short(3.0, 6), "3");
        assert_eq!(short(1200.0, 0), "1200");
    }

    #[test]
    fn finds_the_plane_of_points() {
        // NOTE: z = 0.1 + 0.5x - 0.25y
        let at = |x: f64, y: f64| (x, y, 0.1 + 0.5 * x - 0.25 * y);
        let (plane, off) =
            Plane::through(&[at(0.0, 0.0), at(0.4, 0.0), at(0.0, 0.4), at(0.3, 0.2)]).unwrap();
        assert_eq!(plane.axis, 2);
        assert!((plane.k - 0.1).abs() < 1e-12 && (plane.a - 0.5).abs() < 1e-12);
        assert!((plane.b + 0.25).abs() < 1e-12 && off < 1e-12);
        // NOTE: A vertical side is solved for the coordinate across it
        let (plane, _) =
            Plane::through(&[(0.5, 0.0, 0.0), (0.5, 0.3, 0.0), (0.5, 0.3, 0.2)]).unwrap();
        assert_eq!((plane.axis, plane.k, plane.a, plane.b), (0, 0.5, 0.0, 0.0));
        // NOTE: A vertical line lies on a plane across x or y
        let (plane, _) = Plane::through(&[(0.1, 0.2, -0.5), (0.1, 0.2, 0.5)]).unwrap();
        assert_ne!(plane.axis, 2);
        let (_, off) = Plane::through(&[
            (0.0, 0.0, 0.0),
            (1.0, 0.0, 0.0),
            (0.0, 1.0, 0.0),
            (1.0, 1.0, 0.5),
        ])
        .unwrap();
        assert!(off > 0.1);
    }

    fn spin() -> Spin {
        let projection = crate::projection::Projection3D {
            animation: crate::projection::Animation::Css,
            rectangle: crate::transform::Rectangle::new(0.0, 0.0, 400.0, 400.0),
            limits: [(0.0, 1.0); 3],
            scales: [crate::transform::Scale::Linear; 3],
            view: crate::projection::View::default(),
        };
        projection.spin().unwrap()
    }

    #[test]
    fn cuts_what_is_not_flat_into_flat_pieces() {
        let spin = spin();
        let twisted = Run {
            points: vec![
                (0.0, 0.0, 0.0),
                (0.5, 0.0, 0.0),
                (0.5, 0.5, 0.3),
                (0.0, 0.5, 0.0),
                (0.0, 0.0, 0.0),
            ],
            closed: true,
        };
        let pieces = spin.pieces(std::slice::from_ref(&twisted), Cut::Fill);
        assert_eq!(pieces.len(), 2);
        assert!(pieces.iter().all(|(_, runs)| runs[0].points.len() == 3));
        // NOTE: A helix turns out of the plane of any three points after them
        let helix: Vec<Point3> = (0..9)
            .map(|k| {
                let t = k as f64 * 0.7;
                (0.3 * t.cos(), 0.3 * t.sin(), -0.4 + 0.1 * k as f64)
            })
            .collect();
        let run = Run {
            points: helix,
            closed: false,
        };
        let pieces = spin.pieces(std::slice::from_ref(&run), Cut::Lines);
        assert_eq!(pieces.len(), 4);
        for pair in pieces.windows(2) {
            assert_eq!(pair[0].1[0].points.last(), pair[1].1[0].points.first());
        }
        let flat = Run {
            points: vec![(0.0, 0.0, 0.2), (0.3, 0.0, 0.2), (0.3, 0.4, 0.2)],
            closed: false,
        };
        assert_eq!(spin.pieces(&[flat], Cut::Lines).len(), 1);
    }

    #[test]
    fn writes_shapes_in_pixels_on_their_planes() {
        let spin = spin();
        let side = Run {
            points: vec![(0.5, -0.5, -0.5), (0.5, 0.5, -0.5), (0.5, 0.5, 0.5)],
            closed: true,
        };
        let (plane, runs) = spin.pieces(&[side], Cut::Fill).remove(0);
        let mut out = String::new();
        spin.write_shape(&mut out, &plane, &runs, "--zl:2", None);
        let zoom = spin.zoom();
        let half = short(zoom / 2.0, 1);
        assert!(
            out.starts_with(&format!(
                r#" class="szx" style="--zk:{half};--zl:2" d="m-{half}"#
            )),
            "{out}"
        );
        assert!(out.ends_with(r#"z""#), "{out}");
    }

    #[test]
    fn shows_groups_in_their_quarters_only() {
        let forward = spin();
        let backward = Spin::new(forward.camera, forward.azimuth, -360.0, 12.0);
        for spin in [&forward, &backward] {
            // NOTE: Whether the view at `azimuth` is in the windows of
            // `quarters`, as the style sheet works it out
            let shown = |quarters: &[usize], azimuth: f64| {
                let at = ((azimuth - spin.azimuth) / spin.degrees).rem_euclid(1.0);
                spin.windows(quarters).iter().any(|&(start, turns)| {
                    turns.is_none_or(|turns| (at - start).rem_euclid(1.0) < turns)
                })
            };
            assert!(shown(&[0, 1, 2, 3], 10.0));
            assert!(shown(&[1], 135.0) && !shown(&[1], 315.0));
            // NOTE: On an axis, the view is in the quarter before it, as the
            // faces seen from there have it
            assert!(shown(&[3], 0.0) && !shown(&[0], 0.0));
            assert!(shown(&[0], 90.0) && !shown(&[1], 90.0));
            assert!(shown(&[0], 90.012) && shown(&[1], 90.012));
            assert!(!shown(&[0], 90.02) && shown(&[1], 90.02));
            // NOTE: Quarters next to each other share a window, also across
            // the first frame
            assert!(shown(&[3, 0], 0.0) && shown(&[3, 0], 300.0) && !shown(&[3, 0], 180.0));
            assert_eq!(spin.windows(&[3, 0]).len(), 1);
            assert_eq!(spin.windows(&[0, 2]).len(), 2);
        }
        let markup = forward.shown_in(&[1], "<path/>").to_string();
        assert!(markup.contains(r#"class="szq""#), "{markup}");
        let markup = forward.shown_in(&[0, 1, 2, 3], "<path/>").to_string();
        assert!(!markup.contains("szq"), "{markup}");
    }

    #[test]
    fn scales_dashes_with_the_picture() {
        assert_eq!(
            stroke_style(1.5, Some("5.55,2.4")),
            "--zl:1.5;stroke-dasharray:calc(5.55*var(--szw)) calc(2.4*var(--szw))"
        );
    }
}
