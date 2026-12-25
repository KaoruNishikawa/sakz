//! Artists over a grid in 3D axes, [`Surface`] and [`Mesh`], and the lines
//! of a [`Contour3D`] over a surface, drawn together in one order from back
//! to front, so that lines over a surface show only where the surface does
//! not hide them.
//!
//! Seen from any direction, a line of sight passes over the cells of a grid
//! in order along x and along y, so a cell farther along x, or as far along
//! x and farther along y, is never in front. Each part of these artists is
//! placed at the center of a cell, and drawn in that order: the lines of a
//! mesh after the face of the cell they border nearer the viewer, which they
//! lie on, and before the faces in front of them, and the pieces of contour
//! lines after the face of the cell they cross.

use std::any::Any;
use std::cmp::Ordering;

use svg::node::element::Group;

use super::blocks::{self, Face, Facing};
use super::{px, Artist, Contour3D, Mesh, RenderContext, Surface};
use crate::projection::Projection3D;

/// Width in pixels of the outlines that seal the faces of a surface together.
pub(crate) const SEAL_WIDTH: f64 = 1.0;

/// A face or lines of an artist over a grid, at the center of a cell on the
/// plane of x and y, in the unit space.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Part {
    pub at: (f64, f64),
    pub face: Face,
}

/// What an artist over a grid draws, ready for any facing.
pub(crate) trait GridParts {
    /// The parts seen from `facing`, in any order.
    fn parts(&self, facing: Facing) -> Vec<Part>;
}

/// The parts of `artist`, if it is drawn over a grid: a surface or a mesh,
/// or the lines of a 3D contour plot if `with_surface`, when the axes hold
/// a surface for them to lie on.
pub(crate) fn prepare(
    artist: &dyn Artist,
    ctx: &RenderContext,
    projection: &Projection3D,
    with_surface: bool,
) -> Option<Box<dyn GridParts>> {
    let artist: &dyn Any = artist;
    if let Some(surface) = artist.downcast_ref::<Surface>() {
        return Some(Box::new(surface.prepare(projection)));
    }
    if let Some(mesh) = artist.downcast_ref::<Mesh>() {
        return Some(Box::new(mesh.prepare(ctx, projection)));
    }
    // NOTE: Otherwise drawn whole, so that dash patterns run along them
    if let Some(contour) = artist.downcast_ref::<Contour3D>().filter(|_| with_surface) {
        return Some(Box::new(contour.prepare(ctx, projection)));
    }
    None
}

/// Whether `artist` is a surface.
pub(crate) fn is_surface(artist: &dyn Artist) -> bool {
    let artist: &dyn Any = artist;
    artist.is::<Surface>()
}

/// Draw the parts of `prepared`, given in the order of their artists, from
/// back to front, turning with the view in vector output. Parts at the same
/// cell keep that order.
pub(crate) fn render(
    ctx: &RenderContext,
    projection: &Projection3D,
    prepared: &[Box<dyn GridParts>],
) -> Group {
    let group = Group::new()
        .set("stroke-width", px(SEAL_WIDTH))
        .set("stroke-linejoin", "round")
        .set("stroke-linecap", "round");
    let seen = |facing: Facing| {
        let mut parts: Vec<Part> = prepared.iter().flat_map(|p| p.parts(facing)).collect();
        // NOTE: Stable, so that parts at one cell keep the order of their
        // artists
        parts.sort_by(|a, b| farther_first(facing, a.at, b.at));
        parts.into_iter().map(|part| part.face).collect()
    };
    blocks::render_faces(ctx, projection, &seen, group)
}

/// Which of the cells at `a` and `b` is drawn first from `facing`.
pub(crate) fn farther_first(facing: Facing, a: (f64, f64), b: (f64, f64)) -> Ordering {
    let toward = |v: f64, high: bool| if high { v } else { -v };
    toward(a.0, facing.x)
        .total_cmp(&toward(b.0, facing.x))
        .then(toward(a.1, facing.y).total_cmp(&toward(b.1, facing.y)))
}

/// The center of the cell from `(x[i], y[j])` to `(x[i + 1], y[j + 1])` on
/// the plane of x and y, in the unit space, if it can be shown.
pub(crate) fn cell_at(
    projection: &Projection3D,
    x: &[f64],
    y: &[f64],
    (i, j): (usize, usize),
) -> Option<(f64, f64)> {
    // NOTE: From x and y alone, so that every artist over the same grid puts
    // its parts at exactly the same place
    let z = projection.limits[2].0;
    let a = projection.unit_point((x[i], y[j], z))?;
    let b = projection.unit_point((*x.get(i + 1)?, *y.get(j + 1)?, z))?;
    Some(((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0))
}
