//! Meshes on their own, as wireframes: a saddle, a fine ripple in thin
//! lines, and two meshes that cross. They turn slowly when the SVG output
//! is opened in a browser. Run with `cargo run --example mesh`.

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
    let saddle = |x: f64, y: f64| (x * x - y * y) / 9.0;
    let ripple = |x: f64, y: f64| {
        let r = (x * x + y * y).sqrt();
        (2.0 * r).cos() * (-r * r / 8.0).exp()
    };
    let bump = |x: f64, y: f64| (-(x * x + y * y) / 2.0).exp();
    let tilt = |x: f64, y: f64| 0.5 + 0.12 * (x + y);

    let mut fig = Figure::new();
    fig.set_size_inches(15.0, 6.0);
    // NOTE: Turning with CSS makes the SVG a fraction of the size, for
    // Chromium and Firefox browsers
    fig.set_animation(Animation::Css);
    fig.set_title("sakz meshes").fontsize(16.0);
    let axes = fig.subplots(1, 3);

    // NOTE: In the next color of the cycle, unless given
    let x = grid(15);
    let ax = &mut axes[0];
    ax.mesh(x.clone(), x.clone(), heights(&x, &x, saddle));
    ax.set_title("A wireframe");

    let fine = grid(30);
    let ax = &mut axes[1];
    ax.mesh(fine.clone(), fine.clone(), heights(&fine, &fine, ripple))
        .color("#333333")
        .linewidth(0.4);
    ax.set_title("Thin lines on a fine grid");

    // NOTE: Lines of meshes hide nothing, so both show through each other
    let ax = &mut axes[2];
    ax.mesh(x.clone(), x.clone(), heights(&x, &x, bump));
    ax.mesh(x.clone(), x.clone(), heights(&x, &x, tilt))
        .color("crimson")
        .alpha(0.6);
    ax.set_title("Two meshes that cross");

    for ax in axes.iter_mut() {
        ax.axis(AxisName::X).set_label("x");
        ax.axis(AxisName::Y).set_label("y");
        ax.axis(AxisName::Z).set_label("z");
    }

    std::fs::create_dir_all("examples/output")?;
    fig.save("examples/output/mesh.svg")?;
    fig.save("examples/output/mesh.png")?;
    Ok(())
}
