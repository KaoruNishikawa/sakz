//! Fast and simple plotting library.
//!
//! A [`Figure`] holds a grid of [`Axes`]; each axes holds artists, such as
//! [`Scatter`], drawn in a shared coordinate system.
//!
//! ```no_run
//! use sakz::prelude::*;
//!
//! let mut fig = Figure::new();
//! let ax = fig.gca();
//! ax.scatter(vec![1.0, 2.0, 3.0], vec![3.0, 1.0, 2.0]).color("tab:orange");
//! fig.save("scatter.svg").unwrap();
//! ```

pub mod artists;
pub mod axes;
pub mod error;
pub mod figure;
pub mod prelude;
pub mod style;
pub mod transform;

mod extern_api;
mod saver;

pub use artists::{Artist, Scatter};
pub use axes::Axes;
pub use error::{Error, Result};
pub use figure::{Figure, SubplotParams};
pub use style::Color;
pub use transform::Scale;
