//! Finding where values on a grid cross a level: the lines of a contour
//! plot, and the regions between levels that a filled one paints.
//!
//! Each cell of the grid is cut on its own, by marching squares: values run
//! linearly along the sides of a cell, so a level crosses a side at most
//! once, at the same point seen from either cell. Where a level crosses all
//! four sides, the value at the center of the cell, the mean of its corners,
//! says which corners the region above the level joins, so that lines and
//! filled regions always agree.

use std::collections::HashMap;

/// A point of the grid, by its column and row.
type Node = (usize, usize);

/// Where a vertex of a cut cell lies: on a corner of the cell, or on the
/// side between two corners.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Place {
    Corner(Node),
    /// Between two nodes, the lower one first.
    Side(Node, Node),
}

impl Place {
    /// The side of the cell that runs through `self` and `other`, if any.
    fn side_with(self, other: Place) -> Option<(Node, Node)> {
        let side = |a: Node, b: Node| (a.min(b), a.max(b));
        match (self, other) {
            (Place::Corner(a), Place::Corner(b)) => Some(side(a, b)),
            (Place::Corner(a), Place::Side(p, q)) | (Place::Side(p, q), Place::Corner(a)) => {
                (a == p || a == q).then_some((p, q))
            }
            (Place::Side(p, q), Place::Side(r, s)) => ((p, q) == (r, s)).then_some((p, q)),
        }
    }
}

/// A vertex of a cut cell, in data coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Vertex {
    place: Place,
    pub(super) point: (f64, f64),
    value: f64,
}

/// Which side of a level a region keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Keep {
    AtLeast,
    AtMost,
}

impl Keep {
    fn holds(self, value: f64, level: f64) -> bool {
        match self {
            Keep::AtLeast => value >= level,
            Keep::AtMost => value <= level,
        }
    }

    /// Whether the kept corners of a cell where `level` crosses all four
    /// sides are joined through its center, of value `center`.
    fn joined(self, center: f64, level: f64) -> bool {
        // NOTE: The two regions are each other's complement, so exactly one
        // of them is joined
        match self {
            Keep::AtLeast => center >= level,
            Keep::AtMost => center < level,
        }
    }
}

/// A part of a cell on one side of a level: a polygon, with the sides of it
/// that run along the level.
#[derive(Clone, Debug, PartialEq)]
struct Piece {
    vertices: Vec<Vertex>,
    /// Pairs of vertices on the level, joined across the cell.
    cuts: Vec<(Vertex, Vertex)>,
}

/// A cell of the grid, or the triangle left of it with a corner missing.
#[derive(Clone, Debug)]
struct Cell {
    /// The node at its lowest corner.
    node: Node,
    /// Its corners, in order around it.
    corners: Vec<Vertex>,
    /// The mean of the values at its corners.
    center: f64,
}

/// A piece of a line at a level, across one cell of the grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Segment {
    /// The node at the lowest corner of the cell.
    pub(super) cell: Node,
    pub(super) ends: [(f64, f64); 2],
}

/// A grid of values: `values[j][i]` at `(x[i], y[j])`.
#[derive(Clone, Copy, Debug)]
pub(super) struct Grid<'a> {
    pub(super) x: &'a [f64],
    pub(super) y: &'a [f64],
    pub(super) values: &'a [Vec<f64>],
}

impl Grid<'_> {
    fn vertex(&self, (i, j): Node) -> Vertex {
        Vertex {
            place: Place::Corner((i, j)),
            point: (self.x[i], self.y[j]),
            value: self.values[j][i],
        }
    }

    /// The point where `level` crosses the side from `a` to `b`, the lower
    /// node first, so that both cells along the side find the same point.
    fn crossing(&self, (a, b): (Node, Node), level: f64) -> Vertex {
        let (a, b) = (self.vertex(a), self.vertex(b));
        let t = (level - a.value) / (b.value - a.value);
        let along = |p: f64, q: f64| p + (q - p) * t;
        let Place::Corner(a_node) = a.place else {
            unreachable!("nodes are corners")
        };
        let Place::Corner(b_node) = b.place else {
            unreachable!("nodes are corners")
        };
        Vertex {
            place: Place::Side(a_node, b_node),
            point: (along(a.point.0, b.point.0), along(a.point.1, b.point.1)),
            value: level,
        }
    }

    /// The cells of the grid, or the triangle of three corners of those
    /// missing one, through corners that have values and are `usable`.
    fn cells<'s>(&'s self, usable: &'s dyn Fn(Node) -> bool) -> impl Iterator<Item = Cell> + 's {
        let (columns, rows) = (self.x.len(), self.y.len());
        (0..rows.saturating_sub(1)).flat_map(move |j| {
            (0..columns.saturating_sub(1)).filter_map(move |i| {
                // NOTE: As matplotlib's `corner_mask`, so that the edges of
                // missing values are not jagged
                let corners: Vec<Vertex> = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)]
                    .into_iter()
                    .filter(|&n| usable(n))
                    .map(|n| self.vertex(n))
                    .filter(|c| c.value.is_finite())
                    .collect();
                if corners.len() < 3 {
                    return None;
                }
                let center = corners.iter().map(|c| c.value).sum::<f64>() / corners.len() as f64;
                Some(Cell {
                    node: (i, j),
                    corners,
                    center,
                })
            })
        })
    }

    /// The parts of `polygon`, a part of a cell whose center has the value
    /// `center`, on the `keep` side of `level`.
    fn cut(&self, polygon: &[Vertex], level: f64, keep: Keep, center: f64) -> Vec<Piece> {
        let kept: Vec<bool> = polygon.iter().map(|v| keep.holds(v.value, level)).collect();
        let Some(start) = kept.iter().position(|k| !k) else {
            return vec![Piece {
                vertices: polygon.to_vec(),
                cuts: Vec::new(),
            }];
        };
        // NOTE: Walking from a vertex that is not kept, each run of kept
        // vertices starts and ends where the polygon crosses the level
        let n = polygon.len();
        let mut runs: Vec<Vec<Vertex>> = Vec::new();
        for k in start..start + n {
            let (from, to) = (k % n, (k + 1) % n);
            let crossing = || {
                let side = polygon[from]
                    .place
                    .side_with(polygon[to].place)
                    .expect("levels cross only the sides of cells");
                self.crossing(side, level)
            };
            match (kept[from], kept[to]) {
                (false, true) => runs.push(vec![crossing(), polygon[to]]),
                (true, true) => runs.last_mut().expect("a run started").push(polygon[to]),
                (true, false) => runs.last_mut().expect("a run started").push(crossing()),
                (false, false) => {}
            }
        }
        let ends = |run: &Vec<Vertex>| (run[0], *run.last().expect("runs are not empty"));
        if runs.len() == 2 && !keep.joined(center, level) {
            runs.into_iter()
                .map(|run| {
                    let (first, last) = ends(&run);
                    Piece {
                        vertices: run,
                        cuts: vec![(last, first)],
                    }
                })
                .collect()
        } else if runs.is_empty() {
            Vec::new()
        } else {
            let cuts = (0..runs.len())
                .map(|r| (ends(&runs[r]).1, ends(&runs[(r + 1) % runs.len()]).0))
                .collect();
            vec![Piece {
                vertices: runs.concat(),
                cuts,
            }]
        }
    }

    /// The lines where the values cross `level`, through the cells whose
    /// corners are all `usable`, as runs of points. A line around a region
    /// inside the grid ends where it starts.
    pub(super) fn lines(&self, level: f64, usable: &dyn Fn(Node) -> bool) -> Vec<Vec<(f64, f64)>> {
        let segments: Vec<(Vertex, Vertex)> = self
            .crossings(level, usable)
            .into_iter()
            .map(|(_, segment)| segment)
            .collect();
        join(&segments)
    }

    /// The pieces of the lines where the values cross `level`, each across
    /// one cell, through the cells whose corners are all `usable`.
    pub(super) fn segments(&self, level: f64, usable: &dyn Fn(Node) -> bool) -> Vec<Segment> {
        self.crossings(level, usable)
            .into_iter()
            .map(|(cell, (a, b))| Segment {
                cell,
                ends: [a.point, b.point],
            })
            .collect()
    }

    /// The segments where the values cross `level`, with the node at the
    /// lowest corner of the cell each crosses.
    fn crossings(
        &self,
        level: f64,
        usable: &dyn Fn(Node) -> bool,
    ) -> Vec<(Node, (Vertex, Vertex))> {
        self.cells(usable)
            .flat_map(|cell| {
                self.cut(&cell.corners, level, Keep::AtLeast, cell.center)
                    .into_iter()
                    .flat_map(move |piece| piece.cuts.into_iter().map(move |cut| (cell.node, cut)))
            })
            .collect()
    }

    /// The region where the values are from `low` to `high`, through the
    /// cells whose corners are all `usable`, as polygons that meet without
    /// overlapping, all running the same way around.
    pub(super) fn region(
        &self,
        low: f64,
        high: f64,
        usable: &dyn Fn(Node) -> bool,
    ) -> Vec<Vec<(f64, f64)>> {
        let mut polygons = Vec::new();
        // NOTE: Cells wholly in the region are merged along each row, which
        // keeps the output of large regions small
        let mut whole: Option<(Node, [Vertex; 4])> = None;
        fn flush(whole: &mut Option<(Node, [Vertex; 4])>, polygons: &mut Vec<Vec<(f64, f64)>>) {
            if let Some((_, corners)) = whole.take() {
                polygons.push(corners.iter().map(|c| c.point).collect());
            }
        }
        for cell in self.cells(usable) {
            let Cell {
                node,
                corners,
                center,
            } = cell;
            let inside = corners.iter().all(|c| (low..=high).contains(&c.value));
            if let (true, Ok(corners)) = (inside, <[Vertex; 4]>::try_from(corners.as_slice())) {
                match &mut whole {
                    Some((last, run)) if (last.0 + 1, last.1) == node => {
                        run[1] = corners[1];
                        run[2] = corners[2];
                        *last = node;
                    }
                    _ => {
                        flush(&mut whole, &mut polygons);
                        whole = Some((node, corners));
                    }
                }
                continue;
            }
            flush(&mut whole, &mut polygons);
            for above in self.cut(&corners, low, Keep::AtLeast, center) {
                for piece in self.cut(&above.vertices, high, Keep::AtMost, center) {
                    let polygon: Vec<(f64, f64)> = piece.vertices.iter().map(|v| v.point).collect();
                    // NOTE: Values that only touch a level, at a corner or
                    // along a side, leave a polygon without area
                    if twice_area(&polygon) != 0.0 {
                        polygons.push(polygon);
                    }
                }
            }
        }
        flush(&mut whole, &mut polygons);
        polygons
    }
}

/// Twice the signed area of `polygon`, positive if it runs counterclockwise
/// with y up.
fn twice_area(polygon: &[(f64, f64)]) -> f64 {
    (0..polygon.len())
        .map(|k| {
            let (a, b) = (polygon[k], polygon[(k + 1) % polygon.len()]);
            a.0 * b.1 - b.0 * a.1
        })
        .sum()
}

/// Join segments that share ends into runs of points.
fn join(segments: &[(Vertex, Vertex)]) -> Vec<Vec<(f64, f64)>> {
    // NOTE: Each end lies on a side of a cell, which at most the two cells
    // along it share
    let mut at: HashMap<Place, Vec<usize>> = HashMap::new();
    for (s, (a, b)) in segments.iter().enumerate() {
        at.entry(a.place).or_default().push(s);
        at.entry(b.place).or_default().push(s);
    }
    let mut used = vec![false; segments.len()];
    let mut runs = Vec::new();
    let follow = |start: Vertex, used: &mut Vec<bool>| {
        let mut run = vec![start.point];
        let mut end = start;
        while let Some(&s) = at[&end.place].iter().find(|&&s| !used[s]) {
            used[s] = true;
            let (a, b) = segments[s];
            end = if a.place == end.place { b } else { a };
            run.push(end.point);
        }
        run
    };
    // NOTE: Lines that end, at the edge of the grid or of missing values,
    // are followed from one end, so they are not broken in two
    let open_ends: Vec<Vertex> = segments
        .iter()
        .flat_map(|(a, b)| [*a, *b])
        .filter(|v| at[&v.place].len() == 1)
        .collect();
    for end in open_ends {
        if !used[at[&end.place][0]] {
            runs.push(follow(end, &mut used));
        }
    }
    for s in 0..segments.len() {
        if !used[s] {
            runs.push(follow(segments[s].0, &mut used));
        }
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn usable(_: Node) -> bool {
        true
    }

    fn close(a: (f64, f64), b: (f64, f64)) -> bool {
        (a.0 - b.0).abs() < 1e-12 && (a.1 - b.1).abs() < 1e-12
    }

    #[test]
    fn closes_a_line_around_a_peak() {
        let values = vec![
            vec![0.0, 0.0, 0.0],
            vec![0.0, 2.0, 0.0],
            vec![0.0, 0.0, 0.0],
        ];
        let grid = Grid {
            x: &[0.0, 1.0, 2.0],
            y: &[0.0, 1.0, 2.0],
            values: &values,
        };
        let lines = grid.lines(1.0, &usable);
        assert_eq!(lines.len(), 1, "{lines:?}");
        let line = &lines[0];
        // NOTE: A diamond halfway between the peak and its neighbors
        assert_eq!(line.len(), 5, "{line:?}");
        assert!(close(line[0], line[4]), "{line:?}");
        for point in [(0.5, 1.0), (1.5, 1.0), (1.0, 0.5), (1.0, 1.5)] {
            assert!(
                line.iter().any(|p| close(*p, point)),
                "{point:?} in {line:?}"
            );
        }
    }

    #[test]
    fn follows_open_lines_from_one_end() {
        let values = vec![vec![0.0, 1.0, 2.0, 3.0], vec![0.0, 1.0, 2.0, 3.0]];
        let grid = Grid {
            x: &[0.0, 1.0, 2.0, 3.0],
            y: &[0.0, 1.0],
            values: &values,
        };
        let lines = grid.lines(1.5, &usable);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].len(), 2);
        assert!(lines[0].iter().all(|p| p.0 == 1.5));
    }

    #[test]
    fn keeps_the_triangle_of_cells_missing_a_corner() {
        let values = vec![vec![0.0, f64::NAN, 2.0], vec![0.0, 1.0, 2.0]];
        let grid = Grid {
            x: &[0.0, 1.0, 2.0],
            y: &[0.0, 1.0],
            values: &values,
        };
        // NOTE: The first cell keeps the triangle of (0, 0), (1, 1) and
        // (0, 1), which the level crosses on its diagonal
        let lines = grid.lines(0.5, &usable);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].iter().any(|p| close(*p, (0.5, 0.5))), "{lines:?}");
        assert!(lines[0].iter().any(|p| close(*p, (0.5, 1.0))), "{lines:?}");
        let triangles = grid.region(-1.0, 3.0, &usable);
        assert_eq!(triangles.len(), 2);
        assert!(triangles.iter().all(|t| t.len() == 3));
        let total: f64 = triangles.iter().map(|t| twice_area(t) / 2.0).sum();
        assert!((total - 1.0).abs() < 1e-12, "{total}");
    }

    #[test]
    fn decides_saddles_by_the_center() {
        let x = [0.0, 1.0];
        let ends = |values: Vec<Vec<f64>>| {
            let grid = Grid {
                x: &x,
                y: &x,
                values: &values,
            };
            let lines = grid.lines(1.0, &usable);
            assert_eq!(lines.len(), 2, "{lines:?}");
            (lines.concat(), grid.region(1.0, 10.0, &usable).len())
        };
        // NOTE: The corners at (0, 0) and (1, 1) are above the level. With
        // the center above it too, the region above is joined, and the lines
        // cut off the corners below: (1, 0) from (0.5, 0) to (1, 1/3)
        let (lines, regions) = ends(vec![vec![2.0, 0.0], vec![0.0, 3.0]]);
        assert!(lines.iter().any(|p| close(*p, (0.5, 0.0))), "{lines:?}");
        assert!(
            lines.iter().any(|p| close(*p, (1.0, 1.0 / 3.0))),
            "{lines:?}"
        );
        assert_eq!(regions, 1);
        // NOTE: With the center below, they cut off the corners above: (0, 0)
        // from (1/3, 0) to (0, 1/3)
        let (lines, regions) = ends(vec![vec![2.0, -1.0], vec![-1.0, 2.0]]);
        assert!(
            lines.iter().any(|p| close(*p, (1.0 / 3.0, 0.0))),
            "{lines:?}"
        );
        assert!(
            lines.iter().any(|p| close(*p, (0.0, 1.0 / 3.0))),
            "{lines:?}"
        );
        assert_eq!(regions, 2);
    }

    #[test]
    fn fills_between_levels_with_polygons_that_tile() {
        let values: Vec<Vec<f64>> = (0..4)
            .map(|j| (0..5).map(|i| ((i * 7 + j * 3) % 5) as f64).collect())
            .collect();
        let axis = |n: usize| (0..n).map(|k| k as f64).collect::<Vec<f64>>();
        let (x, y) = (axis(5), axis(4));
        let grid = Grid {
            x: &x,
            y: &y,
            values: &values,
        };
        let levels = [-1.0, 0.5, 1.5, 2.5, 3.5, 5.0];
        // NOTE: The bands cover the grid exactly, each polygon the same way
        // around as the cells
        let total: f64 = levels
            .windows(2)
            .flat_map(|pair| grid.region(pair[0], pair[1], &usable))
            .map(|polygon| {
                let twice = twice_area(&polygon);
                assert!(twice >= -1e-12, "{polygon:?}");
                twice / 2.0
            })
            .sum();
        assert!((total - 4.0 * 3.0).abs() < 1e-9, "{total}");
        // NOTE: Cells wholly in the region are merged along rows
        assert_eq!(grid.region(-1.0, 5.0, &usable).len(), 3);
    }

    #[test]
    fn leaves_out_cells_that_cannot_be_used() {
        let values = vec![vec![0.0, 1.0, 2.0], vec![0.0, 1.0, 2.0]];
        let grid = Grid {
            x: &[0.0, 1.0, 2.0],
            y: &[0.0, 1.0],
            values: &values,
        };
        let left_only = |(i, _): Node| i < 2;
        assert_eq!(grid.lines(1.5, &left_only).len(), 0);
        assert_eq!(grid.lines(0.5, &left_only).len(), 1);
        assert_eq!(grid.region(0.0, 2.0, &left_only).len(), 1);
    }
}
