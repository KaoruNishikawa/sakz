//! The commonly used items: `use sakz::prelude::*;`.

pub use crate::artists::{Artist, Bar, Bar3D, BarOrientation, Line, Scatter};
pub use crate::axes::{Aspect, Axes};
pub use crate::axis::{AxisName, TickDirection};
pub use crate::figure::Figure;
pub use crate::legend::LegendLoc;
pub use crate::projection::Rotation;
pub use crate::saver::ImageFormat;
pub use crate::style::{
    BuiltinColormap, Color, Colormap, Dash, LineFormat, LineStyle, Marker, Norm,
};
pub use crate::transform::Scale;
