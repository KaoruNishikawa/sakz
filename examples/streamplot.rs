//! Stream plots: lines that follow a vector field on a grid, in 2D and 3D.
//! The 3D plot turns slowly when the SVG output is opened in a browser, or
//! the AVIF output is shown. Run with `cargo run --example streamplot`.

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
    fig.set_title("sakz stream plots").fontsize(16.0);
    let axes = fig.subplots(1, 2);

    // NOTE: u and v have a row for each y, with a value for each x
    let ax = &mut axes[0];
    let x = linspace(-3.0, 3.0, 90);
    let y = linspace(-2.0, 2.0, 60);
    let field: Vec<Vec<(f64, f64)>> = y
        .iter()
        .map(|&y| x.iter().map(|&x| flow(x, y)).collect())
        .collect();
    let u: Vec<Vec<f64>> = field
        .iter()
        .map(|row| row.iter().map(|f| f.0).collect())
        .collect();
    let v: Vec<Vec<f64>> = field
        .iter()
        .map(|row| row.iter().map(|f| f.1).collect())
        .collect();
    ax.streamplot(x, y, u, v).density(1.2).colormap("plasma");
    ax.colorbar(0).set_label("speed");
    ax.set_aspect(Aspect::Equal);
    ax.set_title("Lines that follow the flow");

    // NOTE: u, v and w have a layer for each z, a row in it for each y, and
    // a value in the row for each x
    let ax = &mut axes[1];
    let grid = linspace(-1.0, 1.0, 17);
    let layers = |component: fn((f64, f64, f64)) -> f64| -> Vec<Vec<Vec<f64>>> {
        grid.iter()
            .map(|&z| {
                grid.iter()
                    .map(|&y| grid.iter().map(|&x| component(swirl(x, y, z))).collect())
                    .collect()
            })
            .collect()
    };
    let (u, v, w) = (layers(|f| f.0), layers(|f| f.1), layers(|f| f.2));
    ax.streamplot3d(grid.clone(), grid.clone(), grid, u, v, w)
        .colormap("plasma");
    ax.set_title("Lines that follow the flow in 3D");

    std::fs::create_dir_all("examples/output")?;
    fig.save("examples/output/streamplot.svg")?;
    fig.save("examples/output/streamplot.png")?;
    fig.save("examples/output/streamplot.avif")?;
    Ok(())
}
