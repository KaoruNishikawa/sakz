//! The data of plots made of points, such as scatter and line plots.

use super::RenderContext;
use crate::projection::Point3;
use crate::style::Steps;
use crate::transform::{DataLimits, Scale};

/// Points in 2D, or in 3D with `z`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Points {
    x: Vec<f64>,
    y: Vec<f64>,
    z: Option<Vec<f64>>,
}

/// A point that can be shown, where it is drawn in the first frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Placed {
    /// Its position in the data.
    pub index: usize,
    /// Its position in pixels.
    pub pixel: (f64, f64),
    /// Its position in the unit box when the axes are 3D, where 2D data is
    /// at `z = 0`.
    pub unit: Option<Point3>,
}

impl Points {
    /// # Panics
    ///
    /// Panics if `x` and `y` have different lengths.
    pub(crate) fn new(x: Vec<f64>, y: Vec<f64>) -> Self {
        assert_eq!(
            x.len(),
            y.len(),
            "x and y must have the same length, got {} and {}",
            x.len(),
            y.len()
        );
        Self { x, y, z: None }
    }

    /// # Panics
    ///
    /// Panics if `x`, `y` and `z` have different lengths.
    pub(crate) fn new_3d(x: Vec<f64>, y: Vec<f64>, z: Vec<f64>) -> Self {
        let mut points = Self::new(x, y);
        assert_eq!(
            points.len(),
            z.len(),
            "x and z must have the same length, got {} and {}",
            points.len(),
            z.len()
        );
        points.z = Some(z);
        points
    }

    pub(crate) fn len(&self) -> usize {
        self.x.len()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.x.is_empty()
    }

    fn iter(&self) -> impl Iterator<Item = (f64, f64)> + '_ {
        self.x.iter().copied().zip(self.y.iter().copied())
    }

    /// The points in 3D, with 2D data at `z = 0`.
    fn iter_3d(&self) -> impl Iterator<Item = Point3> + '_ {
        let z = self
            .z
            .iter()
            .flatten()
            .copied()
            .chain(std::iter::repeat(0.0));
        self.iter().zip(z).map(|((x, y), z)| (x, y, z))
    }

    /// The corners of a step plot through the points, changing value at
    /// `steps`: the value is the last coordinate, and the others the
    /// position, which steps halfway between points for [`Steps::Mid`].
    pub(crate) fn stepped(&self, steps: Steps) -> Self {
        let n = self.len();
        if n == 0 {
            return self.clone();
        }
        // NOTE: Each corner takes its position halfway between two points,
        // the same point twice for a point's own, and its value from one
        let mut corners = vec![((0, 0), 0)];
        for i in 1..n {
            corners.extend(match steps {
                Steps::Pre => [((i - 1, i - 1), i), ((i, i), i)],
                Steps::Post => [((i, i), i - 1), ((i, i), i)],
                Steps::Mid => [((i - 1, i), i - 1), ((i - 1, i), i)],
            });
        }
        if steps == Steps::Mid && n > 1 {
            corners.push(((n - 1, n - 1), n - 1));
        }
        let between = |values: &[f64], (a, b): (usize, usize)| (values[a] + values[b]) / 2.0;
        let x = corners
            .iter()
            .map(|&(at, _)| between(&self.x, at))
            .collect();
        match &self.z {
            Some(z) => Self {
                x,
                y: corners
                    .iter()
                    .map(|&(at, _)| between(&self.y, at))
                    .collect(),
                z: Some(corners.iter().map(|&(_, value)| z[value]).collect()),
            },
            None => Self {
                x,
                y: corners.iter().map(|&(_, value)| self.y[value]).collect(),
                z: None,
            },
        }
    }

    /// The extent of the points that can be shown on `scales`.
    pub(crate) fn data_limits(&self, scales: [Scale; 3]) -> Option<DataLimits> {
        match self.z {
            Some(_) => DataLimits::from_points_3d(self.iter_3d(), scales),
            None => DataLimits::from_points(self.iter(), scales),
        }
    }

    /// The points that can be shown, in order.
    pub(crate) fn place(&self, ctx: &RenderContext) -> Vec<Placed> {
        match ctx.projection {
            Some(projection) => {
                let camera = projection.camera();
                self.iter_3d()
                    .enumerate()
                    .filter_map(|(index, p)| {
                        let unit = projection.unit_point(p)?;
                        Some(Placed {
                            index,
                            pixel: camera.project(unit),
                            unit: Some(unit),
                        })
                    })
                    .collect()
            }
            None => self
                .iter()
                .enumerate()
                .filter_map(|(index, (x, y))| {
                    Some(Placed {
                        index,
                        pixel: ctx.transform.apply(x, y)?,
                        unit: None,
                    })
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn xy(points: &Points) -> Vec<(f64, f64)> {
        points.iter().collect()
    }

    #[test]
    fn steps_at_the_start_end_or_middle_of_intervals() {
        let points = Points::new(vec![0.0, 1.0, 3.0], vec![5.0, 6.0, 7.0]);
        assert_eq!(
            xy(&points.stepped(Steps::Pre)),
            [(0.0, 5.0), (0.0, 6.0), (1.0, 6.0), (1.0, 7.0), (3.0, 7.0)]
        );
        assert_eq!(
            xy(&points.stepped(Steps::Post)),
            [(0.0, 5.0), (1.0, 5.0), (1.0, 6.0), (3.0, 6.0), (3.0, 7.0)]
        );
        assert_eq!(
            xy(&points.stepped(Steps::Mid)),
            [
                (0.0, 5.0),
                (0.5, 5.0),
                (0.5, 6.0),
                (2.0, 6.0),
                (2.0, 7.0),
                (3.0, 7.0)
            ]
        );
    }

    #[test]
    fn steps_z_along_the_path_in_3d() {
        let points = Points::new_3d(vec![0.0, 2.0], vec![0.0, 4.0], vec![1.0, 3.0]);
        let corners: Vec<Point3> = points.stepped(Steps::Mid).iter_3d().collect();
        assert_eq!(
            corners,
            [
                (0.0, 0.0, 1.0),
                (1.0, 2.0, 1.0),
                (1.0, 2.0, 3.0),
                (2.0, 4.0, 3.0)
            ]
        );
    }

    #[test]
    fn steps_of_one_point_or_none_are_the_points() {
        for steps in [Steps::Pre, Steps::Post, Steps::Mid] {
            assert!(Points::new(vec![], vec![]).stepped(steps).is_empty());
            let one = Points::new(vec![1.0], vec![2.0]);
            assert_eq!(one.stepped(steps), one);
        }
    }
}
