//! Drawings in the style of TikZ: paths and nodes placed by coordinates.
//!
//! A [`Drawing`] holds [`DrawPath`]s and [`Node`]s, drawn in the order they
//! were added. Coordinates are data coordinates; lengths such as line widths
//! and node sizes are in points, converted with the drawing's
//! [`Drawing::points_per_unit`] where they need data units.

use std::fmt::Write;
use std::str::FromStr;

use svg::node::element::{Group, Path};

use super::{paint, px, Artist, RenderContext};
use crate::error::{Error, Result};
use crate::style::{Color, Dash};
use crate::text::{self, HorizontalAlignment, Placement, RichText, VerticalAlignment};
use crate::transform::{DataLimits, Scale};

/// A point in data coordinates.
pub type Point = (f64, f64);

/// Points per centimeter: a drawing with this scale has 1 unit = 1 cm, as TikZ.
pub const POINTS_PER_CENTIMETER: f64 = 72.0 / 2.54;

/// A piece of a path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Segment {
    /// Start a new subpath at the point.
    MoveTo(Point),
    LineTo(Point),
    /// A cubic Bézier curve through two control points to the last point.
    CurveTo(Point, Point, Point),
    /// Close the subpath with a line back to where it started.
    Close,
}

/// The mark at an end of a path, with TikZ's names.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ArrowTip {
    #[default]
    None,
    /// TikZ's default tip, `to`: two curved barbs.
    To,
    /// `stealth`: a filled, notched arrowhead.
    Stealth,
    /// `latex`: a filled triangle.
    Latex,
}

impl ArrowTip {
    fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "" => ArrowTip::None,
            "<" | ">" | "to" => ArrowTip::To,
            "stealth" => ArrowTip::Stealth,
            "latex" => ArrowTip::Latex,
            _ => return None,
        })
    }
}

/// The tips at the start and end of a path.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Arrows {
    pub start: ArrowTip,
    pub end: ArrowTip,
}

impl FromStr for Arrows {
    type Err = Error;

    /// Parse TikZ's arrow specification: the start tip, `-`, then the end
    /// tip, as `"->"`, `"<-"`, `"<->"`, `"-stealth"` or `"latex-latex"`.
    fn from_str(s: &str) -> Result<Self> {
        let invalid =
            || Error::InvalidArgument(format!("'{s}' is not a valid arrow specification"));
        let (start, end) = s.split_once('-').ok_or_else(invalid)?;
        Ok(Self {
            start: ArrowTip::parse(start).ok_or_else(invalid)?,
            end: ArrowTip::parse(end).ok_or_else(invalid)?,
        })
    }
}

/// How the outline of a path or node is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    pub color: Color,
    /// Width in points. TikZ's default, `thin`, is `0.4`.
    pub width: f64,
    pub dash: Dash,
}

impl Default for Stroke {
    fn default() -> Self {
        Self {
            color: Color::BLACK,
            width: 0.4,
            dash: Dash::Solid,
        }
    }
}

impl Stroke {
    fn apply(&self, element: Path, ctx: &RenderContext) -> Path {
        let width = ctx.points_to_pixels(self.width);
        let mut element = paint(element, "stroke", self.color).set("stroke-width", px(width));
        if let Some(dasharray) = self.dash.dasharray(width) {
            element = element.set("stroke-dasharray", dasharray);
        }
        element
    }
}

/// A path: line and curve segments, stroked, filled, or both.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrawPath {
    segments: Vec<Segment>,
    stroke: Option<Stroke>,
    fill: Option<Color>,
    arrows: Arrows,
}

impl DrawPath {
    /// An empty path, neither stroked nor filled.
    pub fn new() -> Self {
        Self::default()
    }

    pub fn move_to(&mut self, p: Point) -> &mut Self {
        self.segments.push(Segment::MoveTo(p));
        self
    }

    pub fn line_to(&mut self, p: Point) -> &mut Self {
        self.segments.push(Segment::LineTo(p));
        self
    }

    pub fn curve_to(&mut self, control1: Point, control2: Point, p: Point) -> &mut Self {
        self.segments.push(Segment::CurveTo(control1, control2, p));
        self
    }

    pub fn close(&mut self) -> &mut Self {
        self.segments.push(Segment::Close);
        self
    }

    /// Draw the outline.
    pub fn stroke(&mut self, stroke: Stroke) -> &mut Self {
        self.stroke = Some(stroke);
        self
    }

    /// Fill the inside, with the nonzero rule.
    pub fn fill(&mut self, color: impl Into<Color>) -> &mut Self {
        self.fill = Some(color.into());
        self
    }

    /// Tips at the ends of a stroked path.
    pub fn arrows(&mut self, arrows: Arrows) -> &mut Self {
        self.arrows = arrows;
        self
    }

    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }

    fn points(&self) -> impl Iterator<Item = Point> + '_ {
        self.segments.iter().flat_map(|s| match *s {
            Segment::MoveTo(p) | Segment::LineTo(p) => vec![p],
            Segment::CurveTo(c1, c2, p) => vec![c1, c2, p],
            Segment::Close => vec![],
        })
    }

    fn render(&self, ctx: &RenderContext) -> Option<Group> {
        let mut segments = self
            .segments
            .iter()
            .map(|s| to_pixels(*s, ctx))
            .collect::<Option<Vec<_>>>()?;
        let mut group = Group::new();

        // NOTE: Tips are drawn at the ends, and the path stops short of
        // filled tips so that its width does not show past their point
        let mut tips = Vec::new();
        if let Some(stroke) = self.stroke {
            let width = ctx.points_to_pixels(stroke.width);
            for (tip, at_end) in [(self.arrows.start, false), (self.arrows.end, true)] {
                if tip == ArrowTip::None {
                    continue;
                }
                if let Some((point, direction)) = end_direction(&segments, at_end) {
                    let shape = TipShape::new(tip, width, ctx.points_to_pixels(1.0));
                    shorten(&mut segments, at_end, direction, shape.setback);
                    tips.push((shape, point, direction));
                }
            }
        }

        let mut path = Path::new().set("d", path_d(&segments));
        path = match self.fill {
            Some(fill) => paint(path, "fill", fill),
            None => path.set("fill", "none"),
        };
        if let Some(stroke) = &self.stroke {
            path = stroke.apply(path, ctx);
        }
        group = group.add(path);
        if let Some(stroke) = &self.stroke {
            for (shape, point, direction) in tips {
                group = group.add(shape.render(point, direction, stroke, ctx));
            }
        }
        Some(group)
    }
}

fn to_pixels(segment: Segment, ctx: &RenderContext) -> Option<Segment> {
    let t = |(x, y): Point| ctx.transform.apply(x, y);
    Some(match segment {
        Segment::MoveTo(p) => Segment::MoveTo(t(p)?),
        Segment::LineTo(p) => Segment::LineTo(t(p)?),
        Segment::CurveTo(c1, c2, p) => Segment::CurveTo(t(c1)?, t(c2)?, t(p)?),
        Segment::Close => Segment::Close,
    })
}

fn path_d(segments: &[Segment]) -> String {
    let mut d = String::new();
    for segment in segments {
        let result = match *segment {
            Segment::MoveTo((x, y)) => write!(d, "M{} {}", px(x), px(y)),
            Segment::LineTo((x, y)) => write!(d, "L{} {}", px(x), px(y)),
            Segment::CurveTo((ax, ay), (bx, by), (x, y)) => write!(
                d,
                "C{} {} {} {} {} {}",
                px(ax),
                px(ay),
                px(bx),
                px(by),
                px(x),
                px(y)
            ),
            Segment::Close => write!(d, "Z"),
        };
        result.expect("writing to a String");
    }
    d
}

fn unit((x, y): Point) -> Option<Point> {
    let length = x.hypot(y);
    (length > 1e-9).then(|| (x / length, y / length))
}

/// The point at the start or end of an open path, and the direction the
/// path leaves it in, outward, in pixels.
fn end_direction(segments: &[Segment], at_end: bool) -> Option<(Point, Point)> {
    if segments.contains(&Segment::Close) {
        return None;
    }
    let toward = |from: Point, to: Point| unit((to.0 - from.0, to.1 - from.1));
    if at_end {
        let last = segments.len().checked_sub(1)?;
        let before = |i: usize| match segments.get(i.checked_sub(1)?)? {
            Segment::MoveTo(p) | Segment::LineTo(p) | Segment::CurveTo(_, _, p) => Some(*p),
            Segment::Close => None,
        };
        match segments[last] {
            Segment::LineTo(p) => Some((p, toward(before(last)?, p)?)),
            Segment::CurveTo(c1, c2, p) => Some((p, toward(c2, p).or_else(|| toward(c1, p))?)),
            _ => None,
        }
    } else {
        let Segment::MoveTo(start) = *segments.first()? else {
            return None;
        };
        match *segments.get(1)? {
            Segment::LineTo(p) => Some((start, toward(p, start)?)),
            Segment::CurveTo(c1, c2, _) => {
                Some((start, toward(c1, start).or_else(|| toward(c2, start))?))
            }
            _ => None,
        }
    }
}

/// Move the start or end of the path `by` pixels back along `direction`.
fn shorten(segments: &mut [Segment], at_end: bool, direction: Point, by: f64) {
    let back = (-direction.0 * by, -direction.1 * by);
    let shift = |p: &mut Point| {
        p.0 += back.0;
        p.1 += back.1;
    };
    if at_end {
        match segments.last_mut() {
            Some(Segment::LineTo(p)) => shift(p),
            Some(Segment::CurveTo(_, c2, p)) => {
                shift(c2);
                shift(p);
            }
            _ => {}
        }
    } else {
        if let Some(Segment::MoveTo(p)) = segments.first_mut() {
            shift(p);
        }
        if let Some(Segment::CurveTo(c1, _, _)) = segments.get_mut(1) {
            shift(c1);
        }
    }
}

/// The size of an arrow tip, in pixels.
struct TipShape {
    tip: ArrowTip,
    length: f64,
    half_width: f64,
    /// How far the line stops short of the point.
    setback: f64,
}

impl TipShape {
    /// The tip for a line `width` pixels wide, where a point is `pt` pixels.
    fn new(tip: ArrowTip, width: f64, pt: f64) -> Self {
        // NOTE: As TikZ's arrows.meta, tips grow with the line: `3pt` plus
        // 4.5 line widths long for the filled ones, and 0.75 times as wide
        let length = match tip {
            ArrowTip::To => 1.6 * pt + 3.0 * width,
            _ => 3.0 * pt + 4.5 * width,
        };
        let (half_width, setback) = match tip {
            ArrowTip::None => (0.0, 0.0),
            ArrowTip::To => (0.95 * length, 0.0),
            ArrowTip::Stealth => (0.375 * length, 0.6 * length),
            ArrowTip::Latex => (0.375 * length, 0.8 * length),
        };
        Self {
            tip,
            length,
            half_width,
            setback,
        }
    }

    fn render(&self, (x, y): Point, (ux, uy): Point, stroke: &Stroke, ctx: &RenderContext) -> Path {
        // NOTE: Along the line `a`, and across it `b`, from the point
        let at = |a: f64, b: f64| (x + ux * a - uy * b, y + uy * a + ux * b);
        let (l, w) = (self.length, self.half_width);
        let p = |(x, y): Point| format!("{} {}", px(x), px(y));
        let d = match self.tip {
            ArrowTip::None => String::new(),
            ArrowTip::To => format!(
                "M{}Q{} {}Q{} {}",
                p(at(-l, w)),
                p(at(-0.25 * l, 0.1 * w)),
                p(at(0.0, 0.0)),
                p(at(-0.25 * l, -0.1 * w)),
                p(at(-l, -w)),
            ),
            ArrowTip::Stealth => format!(
                "M{}L{}L{}L{}Z",
                p(at(0.0, 0.0)),
                p(at(-l, w)),
                p(at(-0.675 * l, 0.0)),
                p(at(-l, -w)),
            ),
            ArrowTip::Latex => format!("M{}L{}L{}Z", p(at(0.0, 0.0)), p(at(-l, w)), p(at(-l, -w))),
        };
        let path = Path::new().set("d", d);
        match self.tip {
            ArrowTip::To => {
                let solid = Stroke {
                    dash: Dash::Solid,
                    ..*stroke
                };
                solid
                    .apply(path, ctx)
                    .set("fill", "none")
                    .set("stroke-linecap", "round")
                    .set("stroke-linejoin", "round")
            }
            _ => paint(path, "fill", stroke.color),
        }
    }
}

/// The outline of a node.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NodeShape {
    #[default]
    Rectangle,
    Circle,
}

impl FromStr for NodeShape {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self> {
        match s {
            "rectangle" => Ok(NodeShape::Rectangle),
            "circle" => Ok(NodeShape::Circle),
            _ => Err(Error::InvalidArgument(format!(
                "'{s}' is not a valid node shape; use 'rectangle' or 'circle'"
            ))),
        }
    }
}

/// A point on the border of a node, with TikZ's names.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Anchor {
    #[default]
    Center,
    North,
    South,
    East,
    West,
    NorthEast,
    NorthWest,
    SouthEast,
    SouthWest,
}

impl Anchor {
    /// The direction of the anchor from the center, as signs of x and y.
    fn signs(&self) -> (f64, f64) {
        match self {
            Anchor::Center => (0.0, 0.0),
            Anchor::North => (0.0, 1.0),
            Anchor::South => (0.0, -1.0),
            Anchor::East => (1.0, 0.0),
            Anchor::West => (-1.0, 0.0),
            Anchor::NorthEast => (1.0, 1.0),
            Anchor::NorthWest => (-1.0, 1.0),
            Anchor::SouthEast => (1.0, -1.0),
            Anchor::SouthWest => (-1.0, -1.0),
        }
    }
}

impl FromStr for Anchor {
    type Err = Error;

    /// Parse TikZ's anchor names, such as `"north east"`, also written with
    /// an underscore, as `"north_east"`.
    fn from_str(s: &str) -> Result<Self> {
        Ok(match s.replace('_', " ").as_str() {
            "center" => Anchor::Center,
            "north" => Anchor::North,
            "south" => Anchor::South,
            "east" => Anchor::East,
            "west" => Anchor::West,
            "north east" => Anchor::NorthEast,
            "north west" => Anchor::NorthWest,
            "south east" => Anchor::SouthEast,
            "south west" => Anchor::SouthWest,
            _ => {
                return Err(Error::InvalidArgument(format!(
                    "'{s}' is not a valid anchor"
                )))
            }
        })
    }
}

/// Height of the text box of a node, as a fraction of the font size: about
/// the height of capitals and a little depth, the same for every text so
/// that nodes in a row line up.
const TEXT_HEIGHT: f64 = 0.75;

/// The width and height of the text of a node in points: of math as
/// typeset, and of other text measured with the system fonts and
/// [`TEXT_HEIGHT`] high.
fn text_size(text: &RichText, fontsize: f64) -> (f64, f64) {
    if text.is_empty() {
        return (0.0, 0.0);
    }
    match text.typeset(fontsize, Color::BLACK, false) {
        Some(image) => (image.width, image.height),
        None => (
            text::measure_width(&text.to_plain_string(), fontsize),
            TEXT_HEIGHT * fontsize,
        ),
    }
}

/// Text placed at a point, optionally in a drawn or filled shape, as a TikZ
/// node. Its [`Node::anchor`] is put at the point. The text may have math
/// between dollar signs.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    text: RichText,
    at: Point,
    anchor: Anchor,
    fontsize: f64,
    color: Color,
    shape: NodeShape,
    padding: f64,
    minimum_size: f64,
    draw: Option<Stroke>,
    fill: Option<Color>,
    /// Width and height of the text in points.
    text_size: (f64, f64),
}

impl Node {
    /// A node with `text` centered at `at`, in a 10-point font, as TikZ.
    pub fn new(text: impl Into<RichText>, at: Point) -> Self {
        let text = text.into();
        let fontsize = 10.0;
        Self {
            text_size: text_size(&text, fontsize),
            text,
            at,
            anchor: Anchor::Center,
            fontsize,
            color: Color::BLACK,
            shape: NodeShape::Rectangle,
            padding: fontsize / 3.0,
            minimum_size: 0.0,
            draw: None,
            fill: None,
        }
    }

    /// Which point of the node is put at its position. Default the center.
    pub fn anchor(&mut self, anchor: Anchor) -> &mut Self {
        self.anchor = anchor;
        self
    }

    /// Font size in points. Default `10`.
    pub fn fontsize(&mut self, size: f64) -> &mut Self {
        self.fontsize = size;
        self.text_size = text_size(&self.text, size);
        self
    }

    /// Color of the text.
    pub fn color(&mut self, color: impl Into<Color>) -> &mut Self {
        self.color = color.into();
        self
    }

    pub fn shape(&mut self, shape: NodeShape) -> &mut Self {
        self.shape = shape;
        self
    }

    /// Space between the text and the border, in points. Default a third of
    /// the font size, as TikZ.
    pub fn padding(&mut self, padding: f64) -> &mut Self {
        self.padding = padding.max(0.0);
        self
    }

    /// The smallest width and height, or diameter for a circle, in points.
    pub fn minimum_size(&mut self, size: f64) -> &mut Self {
        self.minimum_size = size.max(0.0);
        self
    }

    /// Draw the border.
    pub fn draw(&mut self, stroke: Stroke) -> &mut Self {
        self.draw = Some(stroke);
        self
    }

    /// Fill the shape.
    pub fn fill(&mut self, color: impl Into<Color>) -> &mut Self {
        self.fill = Some(color.into());
        self
    }

    pub fn text(&self) -> &RichText {
        &self.text
    }

    /// Half the width and height of the node in points; for a circle, both
    /// are its radius.
    pub fn half_size(&self) -> (f64, f64) {
        let (text_width, text_height) = self.text_size;
        let w = text_width / 2.0 + self.padding;
        let h = text_height / 2.0 + self.padding;
        let min = self.minimum_size / 2.0;
        match self.shape {
            NodeShape::Rectangle => (w.max(min), h.max(min)),
            NodeShape::Circle => {
                let r = w.hypot(h).max(min);
                (r, r)
            }
        }
    }

    /// Where an anchor is from the center, in points.
    fn offset(&self, anchor: Anchor) -> (f64, f64) {
        let (sx, sy) = anchor.signs();
        let (hw, hh) = self.half_size();
        match self.shape {
            NodeShape::Rectangle => (sx * hw, sy * hh),
            NodeShape::Circle => {
                let (ux, uy) = unit((sx, sy)).unwrap_or((0.0, 0.0));
                (ux * hw, uy * hh)
            }
        }
    }

    /// The center, in data coordinates of `points_per_unit` points each.
    pub fn center(&self, points_per_unit: f64) -> Point {
        let (dx, dy) = self.offset(self.anchor);
        (
            self.at.0 - dx / points_per_unit,
            self.at.1 - dy / points_per_unit,
        )
    }

    /// The position of `anchor`, in data coordinates.
    pub fn anchor_point(&self, anchor: Anchor, points_per_unit: f64) -> Point {
        let (cx, cy) = self.center(points_per_unit);
        let (dx, dy) = self.offset(anchor);
        (cx + dx / points_per_unit, cy + dy / points_per_unit)
    }

    /// The point of the border at `degrees` from the center, counterclockwise
    /// from east, in data coordinates.
    pub fn border_at(&self, degrees: f64, points_per_unit: f64) -> Point {
        let (cx, cy) = self.center(points_per_unit);
        let (sin, cos) = degrees.to_radians().sin_cos();
        let (hw, hh) = self.half_size();
        let distance = match self.shape {
            NodeShape::Circle => hw,
            // NOTE: Where the ray leaves the rectangle: at the nearer of
            // its vertical and horizontal sides
            NodeShape::Rectangle => {
                let to_side = if cos.abs() > 1e-12 {
                    hw / cos.abs()
                } else {
                    f64::INFINITY
                };
                let to_top = if sin.abs() > 1e-12 {
                    hh / sin.abs()
                } else {
                    f64::INFINITY
                };
                to_side.min(to_top)
            }
        };
        (
            cx + cos * distance / points_per_unit,
            cy + sin * distance / points_per_unit,
        )
    }

    /// The point of the border on the line from the center toward `p`, or
    /// the center if `p` is the center.
    pub fn border_toward(&self, p: Point, points_per_unit: f64) -> Point {
        let (cx, cy) = self.center(points_per_unit);
        if (p.0 - cx).hypot(p.1 - cy) < 1e-12 {
            return (cx, cy);
        }
        self.border_at((p.1 - cy).atan2(p.0 - cx).to_degrees(), points_per_unit)
    }

    fn render(&self, ctx: &RenderContext, points_per_unit: f64) -> Option<Group> {
        let (cx, cy) = self.center(points_per_unit);
        let (x, y) = ctx.transform.apply(cx, cy)?;
        let (hw, hh) = self.half_size();
        let (hw, hh) = (ctx.points_to_pixels(hw), ctx.points_to_pixels(hh));
        let mut group = Group::new();
        if self.draw.is_some() || self.fill.is_some() {
            let outline = match self.shape {
                NodeShape::Rectangle => format!(
                    "M{} {}H{}V{}H{}Z",
                    px(x - hw),
                    px(y - hh),
                    px(x + hw),
                    px(y + hh),
                    px(x - hw)
                ),
                NodeShape::Circle => format!(
                    "M{} {}A{r} {r} 0 1 0 {} {}A{r} {r} 0 1 0 {} {}Z",
                    px(x - hw),
                    px(y),
                    px(x + hw),
                    px(y),
                    px(x - hw),
                    px(y),
                    r = px(hw)
                ),
            };
            let mut shape = Path::new().set("d", outline);
            shape = match self.fill {
                Some(fill) => paint(shape, "fill", fill),
                None => shape.set("fill", "none"),
            };
            if let Some(stroke) = &self.draw {
                shape = stroke.apply(shape, ctx);
            }
            group = group.add(shape);
        }
        if !self.text.is_empty() {
            let at = Placement::new(x, y, HorizontalAlignment::Center, VerticalAlignment::Center);
            let size = ctx.points_to_pixels(self.fontsize);
            group = group.add(text::draw(&self.text, size, self.color, false, at));
        }
        Some(group)
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Item {
    Path(DrawPath),
    Node(Node),
}

/// Paths and nodes in the style of TikZ, drawn in the order they were added.
///
/// Lengths in points become data units through [`Drawing::points_per_unit`],
/// which must match how the axes show the drawing: a figure sized for
/// [`POINTS_PER_CENTIMETER`] shows 1 unit as 1 cm, as TikZ does. It is not clipped
/// to the axes.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    items: Vec<Item>,
    points_per_unit: f64,
}

impl Drawing {
    pub fn new(points_per_unit: f64) -> Self {
        Self {
            items: Vec::new(),
            points_per_unit,
        }
    }

    /// A drawing of 1 unit = 1 cm, as TikZ.
    pub fn centimeters() -> Self {
        Self::new(POINTS_PER_CENTIMETER)
    }

    pub fn points_per_unit(&self) -> f64 {
        self.points_per_unit
    }

    pub fn add_path(&mut self, path: DrawPath) -> &mut Self {
        self.items.push(Item::Path(path));
        self
    }

    /// Add a node, and return its index, to look it up with [`Drawing::node`].
    pub fn add_node(&mut self, node: Node) -> usize {
        self.items.push(Item::Node(node));
        self.items.len() - 1
    }

    /// The node added as `index`.
    pub fn node(&self, index: usize) -> Option<&Node> {
        match self.items.get(index)? {
            Item::Node(node) => Some(node),
            Item::Path(_) => None,
        }
    }
}

impl Artist for Drawing {
    fn data_limits(&self, scales: [Scale; 3]) -> Option<DataLimits> {
        let unit = self.points_per_unit;
        // NOTE: Paths extend by half their line width, and nodes by their
        // size, around their points
        let boxes = self.items.iter().flat_map(|item| match item {
            Item::Path(path) => {
                let half = path.stroke.map_or(0.0, |s| s.width / 2.0) / unit;
                path.points()
                    .flat_map(|(x, y)| [(x - half, y - half), (x + half, y + half)])
                    .collect::<Vec<_>>()
            }
            Item::Node(node) => {
                let (cx, cy) = node.center(unit);
                let (hw, hh) = node.half_size();
                let border = node.draw.map_or(0.0, |s| s.width / 2.0);
                let (hw, hh) = ((hw + border) / unit, (hh + border) / unit);
                vec![(cx - hw, cy - hh), (cx + hw, cy + hh)]
            }
        });
        DataLimits::from_points(boxes, scales)
    }

    fn render(&self, ctx: &RenderContext) -> Group {
        let mut group = Group::new();
        for item in &self.items {
            let element = match item {
                Item::Path(path) => path.render(ctx),
                Item::Node(node) => node.render(ctx, self.points_per_unit),
            };
            if let Some(element) = element {
                group = group.add(element);
            }
        }
        group
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::artists::Target;
    use crate::transform::{Rectangle, Transform};

    /// A context showing 0..10 on both axes in 100 pixels at 72 dpi.
    fn render(drawing: &Drawing) -> String {
        let transform = Transform {
            rectangle: Rectangle::new(0.0, 0.0, 100.0, 100.0),
            x_limits: (0.0, 10.0),
            y_limits: (0.0, 10.0),
            x_scale: Scale::Linear,
            y_scale: Scale::Linear,
        };
        let ctx = RenderContext {
            transform: &transform,
            dpi: 72.0,
            projection: None,
            target: Target::Vector,
            id: "test",
        };
        drawing.render(&ctx).to_string()
    }

    #[test]
    fn parses_arrows() {
        let arrows: Arrows = "->".parse().unwrap();
        assert_eq!((arrows.start, arrows.end), (ArrowTip::None, ArrowTip::To));
        let arrows: Arrows = "stealth-latex".parse().unwrap();
        assert_eq!(
            (arrows.start, arrows.end),
            (ArrowTip::Stealth, ArrowTip::Latex)
        );
        assert_eq!("-".parse::<Arrows>().unwrap(), Arrows::default());
        assert!(">".parse::<Arrows>().is_err());
        assert!("-diamond".parse::<Arrows>().is_err());
    }

    #[test]
    fn parses_anchors() {
        assert_eq!("north east".parse::<Anchor>().unwrap(), Anchor::NorthEast);
        assert_eq!("south_west".parse::<Anchor>().unwrap(), Anchor::SouthWest);
        assert!("top".parse::<Anchor>().is_err());
    }

    #[test]
    fn draws_paths_in_pixels() {
        let mut path = DrawPath::new();
        path.move_to((0.0, 0.0))
            .line_to((10.0, 0.0))
            .curve_to((10.0, 5.0), (5.0, 10.0), (0.0, 10.0))
            .close()
            .stroke(Stroke::default())
            .fill("red");
        let mut drawing = Drawing::centimeters();
        drawing.add_path(path);
        let svg = render(&drawing);
        assert!(svg.contains(r#"d="M0 100L100 100C100 50 50 0 0 0Z""#));
        assert!(svg.contains(r##"fill="#ff0000""##));
        assert!(svg.contains(r#"stroke-width="0.4""#));
    }

    #[test]
    fn draws_arrow_tips_and_stops_short_of_filled_ones() {
        let mut path = DrawPath::new();
        path.move_to((0.0, 5.0))
            .line_to((10.0, 5.0))
            .stroke(Stroke {
                width: 1.0,
                ..Stroke::default()
            })
            .arrows("latex-to".parse().unwrap());
        let mut drawing = Drawing::centimeters();
        drawing.add_path(path);
        let svg = render(&drawing);
        // NOTE: The latex tip is 7.5 long, and the line stops 6 short of its point
        assert!(svg.contains(r#"d="M6 50L100 50""#), "{svg}");
        assert_eq!(svg.matches("<path").count(), 3);
    }

    #[test]
    fn places_nodes_by_anchor() {
        let mut node = Node::new("", (1.0, 1.0));
        node.padding(0.0)
            .minimum_size(2.0 * POINTS_PER_CENTIMETER)
            .anchor(Anchor::SouthWest);
        assert_eq!(
            node.half_size(),
            (POINTS_PER_CENTIMETER, POINTS_PER_CENTIMETER)
        );
        let unit = POINTS_PER_CENTIMETER;
        let (cx, cy) = node.center(unit);
        assert!((cx - 2.0).abs() < 1e-12 && (cy - 2.0).abs() < 1e-12);
        let ne = node.anchor_point(Anchor::NorthEast, unit);
        assert!((ne.0 - 3.0).abs() < 1e-12 && (ne.1 - 3.0).abs() < 1e-12);
        // NOTE: Toward a far point to the right and a little up, the ray
        // leaves through the east side
        let p = node.border_toward((10.0, 2.5), unit);
        assert!((p.0 - 3.0).abs() < 1e-12 && p.1 > 2.0 && p.1 < 2.2);

        node.shape(NodeShape::Circle);
        let p = node.border_at(90.0, unit);
        let (cx, cy) = node.center(unit);
        assert!((p.0 - cx).abs() < 1e-12 && (p.1 - cy - 1.0).abs() < 1e-12);
    }

    #[test]
    fn sizes_nodes_by_their_text() {
        let short = Node::new("i", (0.0, 0.0));
        let long = Node::new("a much longer label", (0.0, 0.0));
        assert!(long.half_size().0 > 4.0 * short.half_size().0);
        assert_eq!(short.half_size().1, long.half_size().1);
    }

    #[test]
    fn sizes_math_nodes_by_the_typeset_math() {
        let fraction = Node::new(r"$\frac{a}{b}$", (0.0, 0.0));
        let letters = Node::new("ab", (0.0, 0.0));
        assert!(fraction.text().is_math());
        assert!(fraction.half_size().1 > letters.half_size().1);
        let mut drawing = Drawing::centimeters();
        drawing.add_node(fraction);
        assert!(render(&drawing).contains("<svg"));
    }

    #[test]
    fn includes_line_widths_and_nodes_in_its_limits() {
        let mut drawing = Drawing::new(1.0);
        let mut path = DrawPath::new();
        path.move_to((0.0, 0.0))
            .line_to((10.0, 0.0))
            .stroke(Stroke {
                width: 2.0,
                ..Stroke::default()
            });
        drawing.add_path(path);
        let mut node = Node::new("", (20.0, 0.0));
        node.padding(0.0).minimum_size(4.0);
        drawing.add_node(node);
        let limits = drawing.data_limits([Scale::Linear; 3]).unwrap();
        assert_eq!(limits.x, (-1.0, 22.0));
        assert_eq!(limits.y, (-2.0, 2.0));
    }
}
