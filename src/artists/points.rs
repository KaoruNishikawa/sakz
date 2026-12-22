//! The data of plots made of points, such as scatter and line plots.

use super::RenderContext;
use crate::projection::Point3;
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
