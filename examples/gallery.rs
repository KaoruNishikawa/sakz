//! The pictures at the top of the README: one figure of 2D plots, and one of
//! 3D plots, which turn slowly when the SVG output is opened in a browser,
//! and in the AVIF output, an animated image.
//! Run with `cargo run --release --example gallery`.

use std::f64::consts::PI;

use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use sakz::prelude::*;
use sakz::SubplotLayout;

const FRUITS: [&str; 4] = ["apple", "banana", "cherry", "grape"];
const DAYS: [&str; 5] = ["Mon", "Tue", "Wed", "Thu", "Fri"];
const HOURS: [&str; 3] = ["morning", "noon", "evening"];

fn main() -> sakz::Result<()> {
    let mut rng = StdRng::seed_from_u64(0);
    // NOTE: Normal samples by the Box-Muller transform
    let mut normal = |n: usize, mean: f64, deviation: f64| -> Vec<f64> {
        (0..n)
            .map(|_| {
                let (u, v): (f64, f64) = (rng.gen_range(f64::EPSILON..1.0), rng.gen());
                mean + deviation * (-2.0 * u.ln()).sqrt() * (2.0 * PI * v).cos()
            })
            .collect()
    };

    std::fs::create_dir_all("examples/output")?;
    let mut fig = plots_2d(&mut normal);
    fig.save("examples/output/gallery_2d.svg")?;
    fig.save("examples/output/gallery_2d.png")?;
    fig = plots_3d(&mut normal);
    fig.save("examples/output/gallery_3d.svg")?;
    fig.save("examples/output/gallery_3d.png")?;
    fig.save("examples/output/gallery_3d.avif")?;
    Ok(())
}

fn plots_2d(normal: &mut impl FnMut(usize, f64, f64) -> Vec<f64>) -> Figure {
    let mut fig = Figure::new();
    fig.set_size_inches(15.0, 8.5);
    // NOTE: No figure title, so little margin; room between the rows for
    // the x labels
    fig.subplots_adjust(SubplotLayout {
        left: 0.06,
        right: 0.96,
        bottom: 0.08,
        top: 0.95,
        row_spacing: 0.3,
        ..SubplotLayout::default()
    });
    let axes = fig.subplots(2, 3);

    let ax = &mut axes[0];
    let x: Vec<f64> = (0..=200).map(|i| i as f64 * 4.0 * PI / 200.0).collect();
    let damped = |x: &f64| (-x / 8.0).exp();
    ax.line(
        x.clone(),
        x.iter().map(|x| x.sin() * damped(x)).collect::<Vec<_>>(),
    )
    .label("$e^{-x/8} \\sin x$");
    ax.line(
        x.clone(),
        x.iter().map(|x| x.cos() * damped(x)).collect::<Vec<_>>(),
    )
    .linestyle(Dash::Dashed)
    .label("$e^{-x/8} \\cos x$");
    ax.line(x.clone(), x.iter().map(damped).collect::<Vec<_>>())
        .color("gray")
        .linestyle(Dash::Dotted);
    ax.set_title("Lines");
    ax.axis(AxisName::X).set_label("$x$");
    ax.legend();

    let ax = &mut axes[1];
    let (x, y) = (normal(300, 0.0, 1.0), normal(300, 0.0, 1.0));
    let distance: Vec<f64> = x.iter().zip(&y).map(|(x, y)| x.hypot(*y)).collect();
    ax.scatter(x, y)
        .values(distance)
        .colormap("viridis")
        .size(25.0)
        .edgecolor("white")
        .linewidth(0.5);
    ax.colorbar(0).set_label("distance");
    ax.set_aspect(Aspect::Equal);
    ax.set_title("Scatter, colored by value");

    let ax = &mut axes[2];
    let x = ax.axis(AxisName::X).category_positions(FRUITS);
    for (i, (year, sales)) in [
        ("2024", [12.0, 7.0, 5.0, 9.0]),
        ("2025", [14.0, 9.0, 4.0, 11.0]),
    ]
    .into_iter()
    .enumerate()
    {
        ax.bar(x.clone(), sales)
            .width(0.4)
            .offset(0.4 * i as f64 - 0.2)
            .label(year);
    }
    ax.set_title("Bars");
    ax.axis(AxisName::Y).set_label("sales");
    ax.legend().location(LegendLocation::UpperRight);

    let ax = &mut axes[3];
    let edges: Vec<f64> = (0..=24).map(|i| 140.0 + 2.5 * i as f64).collect();
    for (values, label) in [
        (normal(1000, 170.0, 8.0), "before"),
        (normal(1000, 178.0, 6.0), "after"),
    ] {
        ax.histogram(values)
            .bins(edges.clone())
            .alpha(0.6)
            .edgecolor("white")
            .label(label);
    }
    ax.set_title("Histograms");
    ax.axis(AxisName::X).set_label("height [cm]");
    ax.legend();

    let ax = &mut axes[4];
    let x = ax.axis(AxisName::X).category_positions(DAYS);
    let y = ax.axis(AxisName::Y).category_positions(HOURS);
    let visitors = vec![
        vec![12.0, 15.0, 11.0, 18.0, 25.0],
        vec![30.0, 28.0, 33.0, 31.0, 42.0],
        vec![22.0, 19.0, 24.0, 27.0, 38.0],
    ];
    ax.heatmap(x, y, visitors)
        .colormap("magma")
        .edgecolor("white")
        .linewidth(2.0)
        .annotate(true);
    ax.colorbar(0).set_label("visitors");
    ax.set_title("Heatmap, with values in the cells");

    // NOTE: Flow past two eddies turning opposite ways
    let ax = &mut axes[5];
    let eddy = |x: f64, y: f64, cx: f64, cy: f64, strength: f64| {
        let (dx, dy) = (x - cx, y - cy);
        let r2 = dx * dx + dy * dy + 0.3;
        (-strength * dy / r2, strength * dx / r2)
    };
    let flow = |x: f64, y: f64| {
        let (a, b) = (eddy(x, y, -1.0, 0.3, 1.0), eddy(x, y, 1.0, -0.3, -1.0));
        (0.4 + a.0 + b.0, a.1 + b.1)
    };
    let x = spaced(-3.0, 3.0, 90);
    let y = spaced(-2.0, 2.0, 60);
    let component = |f: fn((f64, f64)) -> f64| -> Vec<Vec<f64>> {
        y.iter()
            .map(|&y| x.iter().map(|&x| f(flow(x, y))).collect())
            .collect()
    };
    let (u, v) = (component(|f| f.0), component(|f| f.1));
    ax.streamplot(x.clone(), y.clone(), u, v).colormap("plasma");
    ax.colorbar(0).set_label("speed");
    ax.set_title("Stream plot, colored by speed");
    fig
}

fn plots_3d(normal: &mut impl FnMut(usize, f64, f64) -> Vec<f64>) -> Figure {
    let mut fig = Figure::new();
    fig.set_size_inches(13.5, 9.0);
    // NOTE: 3D axes are square, so a grid of them needs little margin
    fig.subplots_adjust(SubplotLayout {
        left: 0.03,
        right: 0.97,
        bottom: 0.02,
        top: 0.95,
        column_spacing: 0.12,
        row_spacing: 0.12,
    });
    let axes = fig.subplots(2, 3);

    let ax = &mut axes[0];
    let t: Vec<f64> = (0..=60).map(|i| i as f64 * 6.0 * PI / 60.0).collect();
    let (x, y): (Vec<f64>, Vec<f64>) = t.iter().map(|t| (t.cos(), t.sin())).unzip();
    ax.line3d(x.clone(), y.clone(), t.clone())
        .color("gray")
        .zorder(0.5);
    ax.scatter3d(x, y, t.clone())
        .values(t)
        .colormap("viridis")
        .size(18.0)
        .edgecolor("none");
    ax.set_title("Line and scatter");

    // NOTE: A ripple, with a line of the mesh every 4 points of the surface
    let ax = &mut axes[1];
    let grid = spaced(-3.0, 3.0, 25);
    let ripple = on_grid(&grid, |u, v| {
        (1.5 * u.hypot(v)).cos() * (-(u * u + v * v) / 10.0).exp()
    });
    ax.surface(grid.clone(), grid.clone(), ripple.clone())
        .colormap("viridis");
    ax.mesh(grid.clone(), grid, ripple)
        .strides(4, 4)
        .color("black")
        .linewidth(0.4);
    ax.set_title("Surface, with a mesh");

    // NOTE: Two hills and two hollows
    let ax = &mut axes[2];
    let fine = spaced(-3.0, 3.0, 30);
    let hills = on_grid(&fine, |u, v| {
        u.sin() * v.cos() * (-(u * u + v * v) / 8.0).exp()
    });
    ax.contour3d(fine.clone(), fine, hills)
        .levels(16)
        .colormap("plasma");
    ax.set_title("Contour lines");

    let ax = &mut axes[3];
    let x: Vec<f64> = (0..4).map(f64::from).collect();
    let y: Vec<f64> = (0..3).map(f64::from).collect();
    let z: Vec<Vec<f64>> = y
        .iter()
        .map(|j| {
            x.iter()
                .map(|i| 2.0 + (i / 2.0).sin() * (j / 2.0).cos() * 2.0 + j * 0.5)
                .collect()
        })
        .collect();
    ax.bar3d(x, y, z).width(0.7).depth(0.7).colormap("plasma");
    ax.set_title("Bars");

    let ax = &mut axes[4];
    let sites: Vec<f64> = (0..3).map(f64::from).collect();
    let samples: Vec<Vec<Vec<f64>>> = sites
        .iter()
        .map(|j| {
            sites
                .iter()
                .map(|i| normal(50, 3.0 + 2.0 * i + j, 0.6 + 0.4 * j))
                .collect()
        })
        .collect();
    ax.boxplot3d(sites.clone(), sites, samples).color("#f28e2b");
    ax.set_title("Box plots");

    let ax = &mut axes[5];
    let cube: Vec<f64> = (0..3).map(f64::from).collect();
    let values: Vec<Vec<Vec<f64>>> = cube
        .iter()
        .map(|z| {
            cube.iter()
                .map(|y| {
                    cube.iter()
                        .map(|x| {
                            let d = |v: f64| (v - 1.0) * (v - 1.0);
                            (-(d(*x) + d(*y) + d(*z)) / 2.0).exp()
                        })
                        .collect()
                })
                .collect()
        })
        .collect();
    ax.heatmap3d(cube.clone(), cube.clone(), cube, values)
        .size(0.6)
        .colormap("viridis");
    ax.set_title("Heatmap");
    fig
}

/// `n` values spaced evenly from `low` to `high`.
fn spaced(low: f64, high: f64, n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| low + (high - low) * i as f64 / (n - 1) as f64)
        .collect()
}

/// `f(x, y)` at each point of the grid of `values` along both axes: a row
/// for each y, with a value for each x.
fn on_grid(values: &[f64], f: impl Fn(f64, f64) -> f64) -> Vec<Vec<f64>> {
    values
        .iter()
        .map(|&y| values.iter().map(|&x| f(x, y)).collect())
        .collect()
}
