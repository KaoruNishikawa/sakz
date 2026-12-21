use sakz::prelude::*;

/// Points of the Lorenz system from `start`, by Euler steps of `dt`.
fn lorenz(start: (f64, f64, f64), steps: usize, dt: f64) -> [Vec<f64>; 3] {
    let (mut x, mut y, mut z) = start;
    let mut points = [Vec::new(), Vec::new(), Vec::new()];
    for _ in 0..steps {
        points[0].push(x);
        points[1].push(y);
        points[2].push(z);
        let (dx, dy, dz) = (10.0 * (y - x), x * (28.0 - z) - y, x * y - 8.0 / 3.0 * z);
        (x, y, z) = (x + dx * dt, y + dy * dt, z + dz * dt);
    }
    points
}

fn main() -> sakz::Result<()> {
    let mut fig = Figure::new();
    fig.set_size_inches(7.0, 6.0);
    let ax = &mut fig.subplots(1, 1)[0];

    // NOTE: Two paths that start 0.001 apart, and soon part ways
    for (start, label) in [(1.0, "from x = 1"), (1.001, "from x = 1.001")] {
        let [x, y, z] = lorenz((start, 1.0, 1.0), 2000, 0.01);
        ax.plot3d(x, y, z).linewidth(0.8).label(label);
    }
    ax.set_title("The Lorenz attractor, turning in SVG");
    ax.set_xlabel("x");
    ax.set_ylabel("y");
    ax.set_zlabel("z");
    ax.legend().loc(LegendLoc::UpperLeft);

    std::fs::create_dir_all("examples/output")?;
    fig.save("examples/output/line3d.svg")?;
    fig.save("examples/output/line3d.png")?;
    Ok(())
}
