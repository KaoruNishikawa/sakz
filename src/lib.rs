//! Fast and simple plotting library.
//!
//! A [`Figure`] holds a grid of [`Axes`]; each axes holds artists, such as
//! [`Line`], [`Scatter`], [`Bar`], [`Heatmap`] and [`Histogram`], drawn in a shared coordinate system.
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
mod avif;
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
mod spin;
mod ticks;

pub use artists::{
    Artist, Bar, Bar3D, BarColor, BarOrientation, Bins, BoxPlot, BoxPlot3D, BoxStatistics, Contour,
    Contour3D, ContourColor, ContourStyle, EdgeColor, FaceColor, Heatmap, Heatmap3D, Histogram,
    Histogram3D, HistogramStyle, Levels, Line, Mesh, Quiver, Quiver3D, Scatter, Statistic,
    Streamplot, Streamplot3D, Surface, SurfaceColor, Whiskers,
};
pub use axes::{Aspect, Axes};
pub use axis::{Axis, AxisName, TickDirection, TickStyle};
pub use colorbar::Colorbar;
pub use error::{Error, Result};
pub use figure::{Figure, SubplotLayout};
pub use legend::{Legend, LegendLocation};
pub use projection::{Rotation, View};
pub use saver::ImageFormat;
pub use style::{BuiltinColormap, Color, Colormap, Dash, LineFormat, LineStyle, Marker, Steps};
pub use text::{Label, RichText, TextStyle};
pub use transform::Scale;
