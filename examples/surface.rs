//! Surfaces: a shaded surface, one colored by height, one with a mesh over
//! it, and one with contour lines on it. They turn slowly when the SVG
//! output is opened in a browser. Run with `cargo run --example surface`.

use sakz::prelude::*;

/// Points from -3 to 3.
fn grid(n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| -3.0 + 6.0 * i as f64 / (n - 1) as f64)
        .collect()
}

/// `f` at each point of the grid of `x` and `y`: a row for each y, with a
/// value for each x.
fn heights(x: &[f64], y: &[f64], f: impl Fn(f64, f64) -> f64) -> Vec<Vec<f64>> {
    y.iter()
        .map(|&y| x.iter().map(|&x| f(x, y)).collect())
        .collect()
}

fn main() -> sakz::Result<()> {
    let ripple = |x: f64, y: f64| {
        let r = (x * x + y * y).sqrt();
        (2.0 * r).cos() * (-r * r / 8.0).exp()
    };
    let hills = |x: f64, y: f64| {
        (-((x + 1.0).powi(2) + (y - 0.5).powi(2)) / 1.5).exp()
            - 0.6 * (-((x - 1.2).powi(2) + (y + 0.8).powi(2)) / 1.0).exp()
    };

    let mut fig = Figure::new();
    fig.set_size_inches(12.0, 9.0);
    // NOTE: Turning with CSS makes the SVG a fraction of the size, for
    // Chromium and Firefox browsers
    fig.set_animation(Animation::Css);
    fig.set_title("sakz surfaces").fontsize(16.0);
    let axes = fig.subplots(2, 2);

    // NOTE: Shaded by how much each face turns away from the light
    let x = grid(30);
    let ax = &mut axes[0];
    ax.surface(x.clone(), x.clone(), heights(&x, &x, ripple));
    ax.set_title("A shaded surface");

    let ax = &mut axes[1];
    ax.surface(x.clone(), x.clone(), heights(&x, &x, hills))
        .colormap("coolwarm");
    ax.colorbar(0).set_label("height");
    ax.set_title("Colored by height");

    let fine = grid(29);
    let ax = &mut axes[2];
    let z = heights(&fine, &fine, hills);
    ax.surface(fine.clone(), fine.clone(), z.clone())
        .colormap("viridis");
    // NOTE: A mesh over the same grid lies on the edges of the faces; with
    // strides, a line every 4 points leaves the surface its colors
    ax.mesh(fine.clone(), fine, z)
        .strides(4, 4)
        .color("black")
        .linewidth(0.4);
    ax.set_title("With a mesh over it");

    // NOTE: Contour lines of the same heights lie on the surface, which
    // hides those behind it
    let z = heights(&x, &x, hills);
    let ax = &mut axes[3];
    ax.surface(x.clone(), x.clone(), z.clone())
        .colormap("magma");
    ax.contour3d(x.clone(), x, z)
        .levels(10)
        .color("white")
        .linewidth(1.0);
    ax.colorbar(0).set_label("height");
    ax.set_title("With contour lines on it");

    for ax in axes.iter_mut() {
        ax.axis(AxisName::X).set_label("x");
        ax.axis(AxisName::Y).set_label("y");
        ax.axis(AxisName::Z).set_label("z");
    }

    std::fs::create_dir_all("examples/output")?;
    fig.save("examples/output/surface.svg")?;
    fig.save("examples/output/surface.png")?;
    Ok(())
}
