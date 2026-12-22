//! Fast and simple plotting library.
//!
//! A [`Figure`] holds a grid of [`Axes`]; each axes holds artists, such as
//! [`Line`] and [`Scatter`], drawn in a shared coordinate system.
//!
//! ```no_run
//! use sakz::prelude::*;
//!
//! let mut fig = Figure::new();
//! let ax = &mut fig.subplots(1, 1)[0];
//! ax.scatter(vec![1.0, 2.0, 3.0], vec![3.0, 1.0, 2.0]).color("tab:orange");
//! fig.save("scatter.svg").unwrap();
//! ```

pub mod artists;
pub mod axes;
mod axes3d;
pub mod axis;
pub mod colorbar;
pub mod error;
pub mod figure;
pub mod legend;
mod math;
pub mod prelude;
pub mod projection;
pub mod style;
pub mod text;
pub mod transform;

#[cfg(feature = "python")]
mod python;
mod raster;
mod saver;
mod ticks;

pub use artists::{
    Artist, Bar, Bar3D, BarColor, BarOrientation, EdgeColor, FaceColor, Line, Scatter,
};
pub use axes::{Aspect, Axes};
pub use axis::{Axis, AxisName, TickDirection, TickParams};
pub use colorbar::Colorbar;
pub use error::{Error, Result};
pub use figure::{Figure, SubplotParams};
pub use legend::{Legend, LegendLoc};
pub use projection::{Rotation, View};
pub use saver::ImageFormat;
pub use style::{BuiltinColormap, Color, Colormap, Dash, LineFormat, LineStyle, Marker, Norm};
pub use text::{Label, RichText, TextStyle};
pub use transform::Scale;
