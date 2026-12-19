//! A plotting area: a coordinate system and the artists drawn in it.

use std::any::Any;

use svg::node::element::{ClipPath, Definitions, Group, Rectangle};

use crate::artists::{px, Artist, RenderContext, Scatter};
use crate::style::{Color, TAB10};
use crate::transform::{DataLimits, Interval, Rect, Scale, Transform};

/// A plotting area inside a [`Figure`](crate::Figure).
///
/// Create plots with methods such as [`Axes::scatter`], and configure the
/// coordinate system with the `set_*` methods.
pub struct Axes {
    artists: Vec<Box<dyn Artist>>,
    xlim: (Option<f64>, Option<f64>),
    ylim: (Option<f64>, Option<f64>),
    xscale: Scale,
    yscale: Scale,
    margins: (f64, f64),
    facecolor: Color,
    frame_on: bool,
    color_cycle: usize,
}

impl Default for Axes {
    fn default() -> Self {
        Self {
            artists: Vec::new(),
            xlim: (None, None),
            ylim: (None, None),
            xscale: Scale::Linear,
            yscale: Scale::Linear,
            margins: (0.05, 0.05),
            facecolor: Color::WHITE,
            frame_on: true,
            color_cycle: 0,
        }
    }
}

impl Axes {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a scatter plot of `y` against `x`. Its color is the next color of
    /// the default cycle unless set.
    ///
    /// # Panics
    ///
    /// Panics if `x` and `y` have different lengths.
    pub fn scatter(&mut self, x: impl Into<Vec<f64>>, y: impl Into<Vec<f64>>) -> &mut Scatter {
        let color = self.next_color();
        let mut scatter = Scatter::new(x, y);
        scatter.color(color);
        self.add_artist(scatter)
    }

    /// Add any artist, and return it to be configured further.
    pub fn add_artist<A: Artist>(&mut self, artist: A) -> &mut A {
        self.artists.push(Box::new(artist));
        let last: &mut dyn Any = self.artists.last_mut().expect("just pushed").as_mut();
        last.downcast_mut::<A>()
            .expect("the artist just pushed is an A")
    }

    /// The artists in the order they were added.
    pub fn artists(&self) -> impl Iterator<Item = &dyn Artist> {
        self.artists.iter().map(|a| a.as_ref())
    }

    /// The `index`-th artist, if it exists and is an `A`.
    pub fn artist_mut<A: Artist>(&mut self, index: usize) -> Option<&mut A> {
        let artist: &mut dyn Any = self.artists.get_mut(index)?.as_mut();
        artist.downcast_mut::<A>()
    }

    /// Take the next color of the default color cycle.
    pub fn next_color(&mut self) -> Color {
        let color = TAB10[self.color_cycle % TAB10.len()];
        self.color_cycle += 1;
        color
    }

    /// Set the x-axis view limits. Give `None` for a bound to keep it
    /// autoscaled, and `min > max` to invert the axis.
    pub fn set_xlim(
        &mut self,
        min: impl Into<Option<f64>>,
        max: impl Into<Option<f64>>,
    ) -> &mut Self {
        self.xlim = (min.into(), max.into());
        self
    }

    /// Set the y-axis view limits. See [`Axes::set_xlim`].
    pub fn set_ylim(
        &mut self,
        min: impl Into<Option<f64>>,
        max: impl Into<Option<f64>>,
    ) -> &mut Self {
        self.ylim = (min.into(), max.into());
        self
    }

    pub fn set_xscale(&mut self, scale: Scale) -> &mut Self {
        self.xscale = scale;
        self
    }

    pub fn set_yscale(&mut self, scale: Scale) -> &mut Self {
        self.yscale = scale;
        self
    }

    /// Padding added around the data when autoscaling, as a fraction of the
    /// data range. Default `0.05` for both axes.
    pub fn set_margins(&mut self, x: f64, y: f64) -> &mut Self {
        self.margins = (x, y);
        self
    }

    /// Background color of the plotting area.
    pub fn set_facecolor(&mut self, color: impl Into<Color>) -> &mut Self {
        self.facecolor = color.into();
        self
    }

    /// Whether to draw the frame around the plotting area.
    pub fn set_frame_on(&mut self, on: bool) -> &mut Self {
        self.frame_on = on;
        self
    }

    /// The x-axis view limits, autoscaled from the data where not set.
    pub fn get_xlim(&self) -> Interval {
        let data = self.data_limits().map(|l| l.x);
        view_limits(self.xlim, data, self.xscale, self.margins.0)
    }

    /// The y-axis view limits, autoscaled from the data where not set.
    pub fn get_ylim(&self) -> Interval {
        let data = self.data_limits().map(|l| l.y);
        view_limits(self.ylim, data, self.yscale, self.margins.1)
    }

    fn data_limits(&self) -> Option<DataLimits> {
        self.artists
            .iter()
            .filter_map(|a| a.data_limits(self.xscale, self.yscale))
            .reduce(|a, b| a.union(&b))
    }

    pub(crate) fn transform(&self, rect: Rect) -> Transform {
        Transform {
            rect,
            xlim: self.get_xlim(),
            ylim: self.get_ylim(),
            xscale: self.xscale,
            yscale: self.yscale,
        }
    }

    /// Draw the axes into `rect`. `id` must be unique in the document.
    pub(crate) fn render(&self, rect: Rect, dpi: f64, id: &str) -> Group {
        let transform = self.transform(rect);
        let ctx = RenderContext {
            transform: &transform,
            dpi,
        };
        let clip_id = format!("{id}-clip");

        let mut group = Group::new().set("id", id.to_string());
        group = group.add(
            Definitions::new().add(
                ClipPath::new()
                    .set("id", clip_id.clone())
                    .add(rect_element(rect)),
            ),
        );
        group = group.add(
            rect_element(rect)
                .set("fill", self.facecolor.to_hex_rgb())
                .set("fill-opacity", self.facecolor.a),
        );

        let mut artists: Vec<&dyn Artist> = self.artists().collect();
        // NOTE: Stable sort, so artists with the same zorder keep their order
        artists.sort_by(|a, b| a.zorder().total_cmp(&b.zorder()));
        let mut content = Group::new().set("clip-path", format!("url(#{clip_id})"));
        for artist in artists {
            content = content.add(artist.render(&ctx));
        }
        group = group.add(content);

        if self.frame_on {
            group = group.add(
                rect_element(rect)
                    .set("fill", "none")
                    .set("stroke", "black")
                    .set("stroke-width", px(ctx.points_to_px(0.8))),
            );
        }
        group
    }
}

fn rect_element(rect: Rect) -> Rectangle {
    Rectangle::new()
        .set("x", px(rect.x))
        .set("y", px(rect.y))
        .set("width", px(rect.width))
        .set("height", px(rect.height))
}

/// Combine the limits set by the user with the data limits, padded by
/// `margin`, for the bounds the user left unset.
fn view_limits(
    user: (Option<f64>, Option<f64>),
    data: Option<Interval>,
    scale: Scale,
    margin: f64,
) -> Interval {
    if let (Some(min), Some(max)) = user {
        return (min, max);
    }
    let auto = match data {
        Some((min, max)) => {
            // NOTE: Pad in the scale's own space, so log axes are padded evenly
            let (mut lo, mut hi) = (scale.forward(min), scale.forward(max));
            if hi - lo == 0.0 {
                let delta = if lo == 0.0 { 0.05 } else { lo.abs() * 0.05 };
                lo -= delta;
                hi += delta;
            }
            let pad = (hi - lo) * margin;
            (scale.inverse(lo - pad), scale.inverse(hi + pad))
        }
        None => match scale {
            Scale::Linear => (0.0, 1.0),
            Scale::Log => (1.0, 10.0),
        },
    };
    (user.0.unwrap_or(auto.0), user.1.unwrap_or(auto.1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autoscales_with_margins() {
        let mut ax = Axes::new();
        ax.scatter(vec![0.0, 10.0], vec![-1.0, 1.0]);
        assert_eq!(ax.get_xlim(), (-0.5, 10.5));
        assert_eq!(ax.get_ylim(), (-1.1, 1.1));
    }

    #[test]
    fn keeps_user_limits() {
        let mut ax = Axes::new();
        ax.scatter(vec![0.0, 10.0], vec![0.0, 10.0]);
        ax.set_xlim(2.0, None).set_ylim(5.0, -5.0);
        assert_eq!(ax.get_xlim(), (2.0, 10.5));
        assert_eq!(ax.get_ylim(), (5.0, -5.0));
    }

    #[test]
    fn cycles_colors() {
        let mut ax = Axes::new();
        ax.scatter(vec![0.0], vec![0.0]);
        let second = ax.next_color();
        assert_eq!(second, TAB10[1]);
    }

    #[test]
    fn returns_typed_artists() {
        let mut ax = Axes::new();
        ax.scatter(vec![0.0], vec![0.0]).label("a");
        assert_eq!(ax.artist_mut::<Scatter>(0).unwrap().len(), 1);
        assert!(ax.artist_mut::<Scatter>(1).is_none());
    }
}
