//! Box plots: boxes by category, boxes lying along x with whiskers at
//! percentiles, two groups side by side, and 3D boxes over a grid, which
//! turn slowly when the SVG output is opened in a browser. Run with
//! `cargo run --example boxplot`.

use std::f64::consts::PI;

use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use sakz::prelude::*;
use sakz::SubplotLayout;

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

    let mut fig = Figure::new();
    fig.set_size_inches(12.0, 10.0);
    // NOTE: Turning with CSS makes the SVG a fraction of the size, for
    // Chromium and Firefox browsers
    fig.set_animation(Animation::Css);
    fig.set_title("sakz box plots").fontsize(16.0);
    // NOTE: Room between the rows for the x labels
    fig.subplots_adjust(SubplotLayout {
        row_spacing: 0.35,
        ..SubplotLayout::default()
    });
    let axes = fig.subplots(2, 2);

    // NOTE: Positions can be names of categories, as for bars
    let days = ["Mon", "Tue", "Wed", "Thu", "Fri"];
    let waits: Vec<Vec<f64>> = [
        (12.0, 3.0),
        (10.0, 2.0),
        (15.0, 5.0),
        (11.0, 2.5),
        (18.0, 6.0),
    ]
    .iter()
    .map(|&(mean, deviation)| normal(60, mean, deviation))
    .collect();
    let ax = &mut axes[0];
    let x = ax.axis(AxisName::X).category_positions(days);
    ax.boxplot(x, waits);
    ax.axis(AxisName::Y).set_label("wait [min]");
    ax.set_title("Boxes by category");

    let ax = &mut axes[1];
    let sizes: Vec<Vec<f64>> = (0..4)
        .map(|k| normal(200, 50.0 + 8.0 * k as f64, 10.0))
        .collect();
    let y = ax
        .axis(AxisName::Y)
        .category_positions(["A", "B", "C", "D"]);
    ax.boxploth(y, sizes)
        .whiskers(Whiskers::Percentiles(5.0, 95.0))
        .color("#b0c4de")
        .width(0.6);
    ax.axis(AxisName::X).set_label("size");
    ax.axis(AxisName::Y).set_label("batch");
    ax.set_title("Whiskers at the 5th and 95th percentiles");

    // NOTE: Groups side by side, shifted from the positions of the groups
    let ax = &mut axes[2];
    let doses = [1.0, 2.0, 3.0];
    let shift = |by: f64| doses.iter().map(|d| d + by).collect::<Vec<f64>>();
    let placebo: Vec<Vec<f64>> = doses.iter().map(|_| normal(40, 5.0, 1.5)).collect();
    let treated: Vec<Vec<f64>> = doses
        .iter()
        .map(|&d| normal(40, 5.0 + 1.5 * d, 1.5))
        .collect();
    ax.boxplot(shift(-0.2), placebo)
        .width(0.35)
        .label("placebo");
    ax.boxplot(shift(0.2), treated).width(0.35).label("treated");
    ax.axis(AxisName::X).set_label("dose");
    ax.axis(AxisName::Y).set_label("response");
    ax.legend();
    ax.set_title("Two groups side by side");

    // NOTE: A set of values at each point of a grid, in rows for each y
    let ax = &mut axes[3];
    let (x, y) = (vec![0.0, 1.0, 2.0, 3.0], vec![0.0, 1.0, 2.0]);
    let datasets: Vec<Vec<Vec<f64>>> = y
        .iter()
        .map(|&y| {
            x.iter()
                .map(|&x| normal(50, x + 2.0 * y, 0.5 + 0.3 * x))
                .collect()
        })
        .collect();
    ax.boxplot3d(x, y, datasets).color("orange");
    ax.axis(AxisName::X).set_label("x");
    ax.axis(AxisName::Y).set_label("y");
    ax.axis(AxisName::Z).set_label("value");
    ax.set_title("3D boxes over a grid");

    std::fs::create_dir_all("examples/output")?;
    fig.save("examples/output/boxplot.svg")?;
    fig.save("examples/output/boxplot.png")?;
    Ok(())
}
