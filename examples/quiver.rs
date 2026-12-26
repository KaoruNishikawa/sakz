//! Quiver plots: an arrow along a vector at each point, in 2D and 3D. The
//! 3D plot turns slowly when the SVG output is opened in a browser, or the
//! AVIF output is shown. Run with `cargo run --example quiver`.

use sakz::prelude::*;

/// Flow past two eddies turning opposite ways.
fn flow(x: f64, y: f64) -> (f64, f64) {
    let eddy = |cx: f64, cy: f64, strength: f64| {
        let (dx, dy) = (x - cx, y - cy);
        let r2 = dx * dx + dy * dy + 0.3;
        (-strength * dy / r2, strength * dx / r2)
    };
    let (a, b) = (eddy(-1.0, 0.3, 1.0), eddy(1.0, -0.3, -1.0));
    (0.4 + a.0 + b.0, a.1 + b.1)
}

/// Flow turning about the z axis while rising in the middle and sinking
/// at the edges.
fn swirl(x: f64, y: f64, z: f64) -> (f64, f64, f64) {
    let r2 = x * x + y * y;
    (-y - 0.3 * x * z, x - 0.3 * y * z, 0.8 * (1.0 - 1.5 * r2))
}

/// `n` evenly spaced values from `start` to `stop`.
fn linspace(start: f64, stop: f64, n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| start + (stop - start) * i as f64 / (n - 1) as f64)
        .collect()
}

fn main() -> sakz::Result<()> {
    let mut fig = Figure::new();
    fig.set_size_inches(12.0, 5.0);
    fig.set_title("sakz quiver plots").fontsize(16.0);
    let axes = fig.subplots(1, 2);

    // NOTE: An arrow at each point of a grid, colored by speed
    let ax = &mut axes[0];
    let (mut x, mut y, mut u, mut v) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for &py in &linspace(-2.0, 2.0, 15) {
        for &px in &linspace(-3.0, 3.0, 21) {
            let (fu, fv) = flow(px, py);
            x.push(px);
            y.push(py);
            u.push(fu);
            v.push(fv);
        }
    }
    ax.quiver(x, y, u, v).colormap("viridis");
    ax.colorbar(0).set_label("speed");
    ax.set_aspect(Aspect::Equal);
    ax.set_title("Arrows on a grid");

    let ax = &mut axes[1];
    let (mut x, mut y, mut z) = (Vec::new(), Vec::new(), Vec::new());
    let (mut u, mut v, mut w) = (Vec::new(), Vec::new(), Vec::new());
    for &pz in &linspace(-1.0, 1.0, 3) {
        for &py in &linspace(-1.0, 1.0, 5) {
            for &px in &linspace(-1.0, 1.0, 5) {
                let (fu, fv, fw) = swirl(px, py, pz);
                x.push(px);
                y.push(py);
                z.push(pz);
                u.push(fu);
                v.push(fv);
                w.push(fw);
            }
        }
    }
    ax.quiver3d(x, y, z, u, v, w).colormap("viridis");
    ax.set_title("Arrows in 3D");

    std::fs::create_dir_all("examples/output")?;
    fig.save("examples/output/quiver.svg")?;
    fig.save("examples/output/quiver.png")?;
    fig.save("examples/output/quiver.avif")?;
    Ok(())
}
