//! Streamlines of a vector field on a grid, in any number of dimensions,
//! spread out as matplotlib's `streamplot` spreads them.
//!
//! The field's box is divided into cells, coarser than the grid. Each
//! streamline starts in the middle of a cell no line has crossed, from
//! those at the edges of the box inward, and is followed both ways until
//! it leaves the box, comes to rest, or enters a cell another line, or
//! itself, has crossed. Lines too short to show are dropped, and the cells
//! they crossed freed.

/// How long, in boxes, a streamline may run each way from where it starts.
const MAX_LENGTH: f64 = 4.0;
/// How many cells long a streamline must be to be kept, unless it runs a
/// quarter of the box.
const MIN_CELLS: f64 = 3.0;
/// How many steps a streamline takes to cross a cell.
const STEPS_PER_CELL: f64 = 5.0;

/// A vector field on a grid of `D` dimensions.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Field<'a, const D: usize> {
    /// The grid's positions along each axis, increasing.
    pub axes: [&'a [f64]; D],
    /// The components of the vectors along each axis, at each point of the
    /// grid, with the first axis changing fastest.
    pub components: [&'a [f64]; D],
}

impl<const D: usize> Field<'_, D> {
    /// Whether there is a cell between grid points along every axis.
    fn has_cells(&self) -> bool {
        self.axes.iter().all(|axis| axis.len() >= 2)
    }

    /// The value of `values`, given at each point of the grid as the
    /// components are, at `p`, in grid indices, interpolated between the
    /// corners of its cell.
    pub(crate) fn sample(&self, values: &[f64], p: [f64; D]) -> f64 {
        let mut cell = [0; D];
        let mut fraction = [0.0; D];
        for a in 0..D {
            let last = self.axes[a].len() - 2;
            cell[a] = (p[a].floor().max(0.0) as usize).min(last);
            fraction[a] = p[a] - cell[a] as f64;
        }
        let mut sum = 0.0;
        for corner in 0..1usize << D {
            let mut weight = 1.0;
            let mut index = 0;
            let mut stride = 1;
            for a in 0..D {
                let far = corner >> a & 1 == 1;
                weight *= if far { fraction[a] } else { 1.0 - fraction[a] };
                index += (cell[a] + usize::from(far)) * stride;
                stride *= self.axes[a].len();
            }
            // NOTE: Corners that do not count are left out, so that a NaN
            // there does not spread past the grid points next to it
            if weight != 0.0 {
                sum += weight * values[index];
            }
        }
        sum
    }

    /// The position in data of `p`, in grid indices.
    pub(crate) fn data_at(&self, p: [f64; D]) -> [f64; D] {
        std::array::from_fn(|a| {
            let axis = self.axes[a];
            let i = (p[a].floor().max(0.0) as usize).min(axis.len() - 2);
            axis[i] + (p[a] - i as f64) * (axis[i + 1] - axis[i])
        })
    }

    /// The direction of the field at `q`, in the box from 0 to 1 along
    /// each axis, as a vector of length 1 there, or `None` outside the box
    /// or where the field is not finite or is at rest.
    fn direction(&self, q: [f64; D]) -> Option<[f64; D]> {
        if q.iter().any(|v| !(0.0..=1.0).contains(v)) {
            return None;
        }
        let p: [f64; D] = std::array::from_fn(|a| q[a] * (self.axes[a].len() - 1) as f64);
        let mut velocity = [0.0; D];
        for a in 0..D {
            let axis = self.axes[a];
            let i = (p[a].floor() as usize).min(axis.len() - 2);
            // NOTE: In grid indices, then in boxes
            let step = axis[i + 1] - axis[i];
            velocity[a] = self.sample(self.components[a], p) / step / (axis.len() - 1) as f64;
        }
        let speed = velocity.iter().map(|v| v * v).sum::<f64>().sqrt();
        (speed > 0.0 && speed.is_finite()).then(|| velocity.map(|v| v / speed))
    }

    /// Streamlines spread out over `cells` along each axis, as points in
    /// grid indices.
    pub(crate) fn streamlines(&self, cells: [usize; D]) -> Vec<Vec<[f64; D]>> {
        if !self.has_cells() {
            return Vec::new();
        }
        let mut mask = Mask::new(cells);
        let finest = cells.iter().copied().max().unwrap_or(1) as f64;
        let step = 1.0 / (finest * STEPS_PER_CELL);
        let mut lines = Vec::new();
        for start in mask.seeds() {
            if mask.taken(start) {
                continue;
            }
            let q = mask.center(start);
            if self.direction(q).is_none() {
                continue;
            }
            let mut crossed = vec![mask.take(start)];
            let (backward, back) = self.follow(q, -step, &mut mask, &mut crossed);
            let (forward, ahead) = self.follow(q, step, &mut mask, &mut crossed);
            if back + ahead < (MIN_CELLS / finest).min(0.25) {
                for cell in crossed {
                    mask.free(cell);
                }
                continue;
            }
            let line: Vec<[f64; D]> = backward
                .into_iter()
                .rev()
                .chain(std::iter::once(q))
                .chain(forward)
                .map(|q| std::array::from_fn(|a| q[a] * (self.axes[a].len() - 1) as f64))
                .collect();
            lines.push(line);
        }
        lines
    }

    /// The points of the streamline from `start` on, in steps of `step`
    /// boxes, backward if negative, taking the cells it crosses, with how
    /// far it runs.
    fn follow(
        &self,
        start: [f64; D],
        step: f64,
        mask: &mut Mask<D>,
        crossed: &mut Vec<usize>,
    ) -> (Vec<[f64; D]>, f64) {
        let mut points = Vec::new();
        let mut q = start;
        let mut cell = mask.cell(q);
        let mut length = 0.0;
        while length < MAX_LENGTH {
            let Some(k1) = self.direction(q) else {
                break;
            };
            // NOTE: The direction halfway along the step, as in the midpoint
            // method, or at its start where halfway is out of the box
            let half: [f64; D] = std::array::from_fn(|a| q[a] + 0.5 * step * k1[a]);
            let k2 = self.direction(half).unwrap_or(k1);
            let mut next: [f64; D] = std::array::from_fn(|a| q[a] + step * k2[a]);
            // NOTE: A step out of the box ends at its edge
            let inside = (0..D)
                .map(|a| {
                    let moved = next[a] - q[a];
                    if next[a] > 1.0 {
                        (1.0 - q[a]) / moved
                    } else if next[a] < 0.0 {
                        -q[a] / moved
                    } else {
                        1.0
                    }
                })
                .fold(1.0, f64::min);
            if inside < 1.0 {
                if inside <= 1e-9 {
                    break;
                }
                next = std::array::from_fn(|a| (q[a] + inside * (next[a] - q[a])).clamp(0.0, 1.0));
            }
            let entered = mask.cell(next);
            if entered != cell {
                if mask.taken(entered) {
                    break;
                }
                crossed.push(mask.take(entered));
                cell = entered;
            }
            length += (0..D).map(|a| (next[a] - q[a]).powi(2)).sum::<f64>().sqrt();
            points.push(next);
            q = next;
            if inside < 1.0 {
                break;
            }
        }
        (points, length)
    }
}

/// Which cells of the box streamlines have crossed.
struct Mask<const D: usize> {
    cells: [usize; D],
    taken: Vec<bool>,
}

impl<const D: usize> Mask<D> {
    fn new(cells: [usize; D]) -> Self {
        let cells = cells.map(|n| n.max(1));
        Self {
            cells,
            taken: vec![false; cells.iter().product()],
        }
    }

    /// The cell `q`, in the box from 0 to 1, is in.
    fn cell(&self, q: [f64; D]) -> usize {
        let mut index = 0;
        let mut stride = 1;
        for a in 0..D {
            let n = self.cells[a];
            index += ((q[a] * n as f64).floor().max(0.0) as usize).min(n - 1) * stride;
            stride *= n;
        }
        index
    }

    /// The position of each axis of `cell`.
    fn indices(&self, mut cell: usize) -> [usize; D] {
        std::array::from_fn(|a| {
            let i = cell % self.cells[a];
            cell /= self.cells[a];
            i
        })
    }

    /// The middle of `cell`, in the box.
    fn center(&self, cell: usize) -> [f64; D] {
        let indices = self.indices(cell);
        std::array::from_fn(|a| (indices[a] as f64 + 0.5) / self.cells[a] as f64)
    }

    fn taken(&self, cell: usize) -> bool {
        self.taken[cell]
    }

    /// Mark `cell` as crossed, and return it.
    fn take(&mut self, cell: usize) -> usize {
        self.taken[cell] = true;
        cell
    }

    fn free(&mut self, cell: usize) {
        self.taken[cell] = false;
    }

    /// The cells to start streamlines in, in order: from those at the edges
    /// of the box inward, as matplotlib does, so that lines run across the
    /// whole box rather than stopping short of lines started inside.
    fn seeds(&self) -> Vec<usize> {
        let mut seeds: Vec<usize> = (0..self.taken.len()).collect();
        seeds.sort_by_key(|&cell| {
            let indices = self.indices(cell);
            let depth = (0..D)
                .map(|a| indices[a].min(self.cells[a] - 1 - indices[a]))
                .min()
                .unwrap_or(0);
            (depth, cell)
        });
        seeds
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interpolates_between_grid_points() {
        let x = [0.0, 1.0, 3.0];
        let y = [0.0, 2.0];
        // NOTE: The value is x + 10 y at each grid point
        let values = [0.0, 1.0, 3.0, 20.0, 21.0, 23.0];
        let field = Field {
            axes: [&x[..], &y[..]],
            components: [&values[..], &values[..]],
        };
        assert_eq!(field.sample(&values, [1.5, 0.5]), 12.0);
        assert_eq!(field.sample(&values, [2.0, 1.0]), 23.0);
        assert_eq!(field.data_at([1.5, 0.5]), [2.0, 1.0]);
        // NOTE: A NaN at a grid point does not reach its neighbors
        let holed = [0.0, 1.0, 3.0, 20.0, 21.0, f64::NAN];
        assert_eq!(field.sample(&holed, [1.0, 1.0]), 21.0);
        assert!(field.sample(&holed, [1.5, 1.0]).is_nan());
    }

    #[test]
    fn follows_a_uniform_field_across_the_box() {
        let axis: Vec<f64> = (0..5).map(f64::from).collect();
        let u = [1.0; 25];
        let v = [0.0; 25];
        let field = Field {
            axes: [&axis[..], &axis[..]],
            components: [&u[..], &v[..]],
        };
        let lines = field.streamlines([4, 4]);
        // NOTE: A line along each row of cells, from edge to edge
        assert_eq!(lines.len(), 4);
        for line in &lines {
            let (first, last) = (line[0], line[line.len() - 1]);
            assert!(
                first[0].abs() < 1e-9 && (last[0] - 4.0).abs() < 1e-9,
                "{line:?}"
            );
            assert!(line.iter().all(|p| (p[1] - first[1]).abs() < 1e-9));
        }
    }

    #[test]
    fn stops_lines_where_they_meet_others() {
        // NOTE: A vortex: lines go round, and none crosses another's cells
        let axis: Vec<f64> = (0..21).map(|i| f64::from(i) / 10.0 - 1.0).collect();
        let mut u = Vec::new();
        let mut v = Vec::new();
        for y in &axis {
            for x in &axis {
                u.push(-y);
                v.push(*x);
            }
        }
        let field = Field {
            axes: [&axis[..], &axis[..]],
            components: [&u[..], &v[..]],
        };
        let cells = [10, 10];
        let lines = field.streamlines(cells);
        assert!(!lines.is_empty());
        let mask = Mask::new(cells);
        let mut owner = vec![None; 100];
        for (k, line) in lines.iter().enumerate() {
            for p in line {
                let q = p.map(|v| v / 20.0);
                let cell = mask.cell(q);
                assert!(
                    owner[cell].is_none_or(|o| o == k),
                    "cell {cell} crossed twice"
                );
                owner[cell] = Some(k);
            }
        }
    }

    #[test]
    fn follows_fields_in_3d() {
        let axis = [0.0, 1.0, 2.0];
        let u = [0.0; 27];
        let v = [0.0; 27];
        let w = [1.0; 27];
        let field = Field {
            axes: [&axis[..], &axis[..], &axis[..]],
            components: [&u[..], &v[..], &w[..]],
        };
        let lines = field.streamlines([3, 3, 3]);
        assert_eq!(lines.len(), 9);
        assert!(lines
            .iter()
            .all(|line| (line[line.len() - 1][2] - 2.0).abs() < 1e-9));
    }

    #[test]
    fn draws_nothing_without_cells() {
        let x = [0.0];
        let y = [0.0, 1.0];
        let field = Field {
            axes: [&x[..], &y[..]],
            components: [&[1.0, 1.0][..], &[1.0, 1.0][..]],
        };
        assert!(field.streamlines([5, 5]).is_empty());
    }
}
