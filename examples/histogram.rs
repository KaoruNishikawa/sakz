//! Histograms: overlapping samples, a density with the curve it estimates,
//! bins on a log scale, cumulative steps, and 3D histograms of two
//! variables, which turn slowly when the SVG output is opened in a browser.
//! Run with `cargo run --example histogram`.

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
    fig.set_size_inches(15.0, 9.0);
    // NOTE: Turning with CSS makes the SVG a fraction of the size, for
    // Chromium and Firefox browsers
    fig.set_animation(Animation::Css);
    fig.set_title("sakz histograms").fontsize(16.0);
    // NOTE: Room between the rows for the x labels
    fig.subplots_adjust(SubplotLayout {
        row_spacing: 0.35,
        ..SubplotLayout::default()
    });
    let axes = fig.subplots(2, 3);

    let (before, after) = (normal(1000, 170.0, 8.0), normal(1000, 178.0, 6.0));
    let ax = &mut axes[0];
    for (values, label) in [(&before, "before"), (&after, "after")] {
        ax.histogram(values.clone())
            .bins(Bins::Edges(
                (0..=24).map(|i| 140.0 + 2.5 * i as f64).collect(),
            ))
            .alpha(0.6)
            .edgecolor("white")
            .label(label);
    }
    ax.set_title("Two samples in the same bins");
    ax.axis(AxisName::X).set_label("height [cm]");
    ax.axis(AxisName::Y).set_label("count");
    ax.legend();

    // NOTE: The area of a density is 1, as of the curve it estimates
    let ax = &mut axes[1];
    ax.histogram(normal(2000, 0.0, 1.0))
        .bins(30)
        .statistic(Statistic::Density)
        .style(HistogramStyle::Filled)
        .alpha(0.4)
        .edgecolor("tab:blue")
        .label("samples");
    let x: Vec<f64> = (0..=200).map(|i| -4.0 + 0.04 * i as f64).collect();
    let pdf: Vec<f64> = x
        .iter()
        .map(|x| (-x * x / 2.0).exp() / (2.0 * PI).sqrt())
        .collect();
    ax.line(x, pdf)
        .color("black")
        .label("$\\frac{1}{\\sqrt{2\\pi}} e^{-x^2/2}$");
    ax.set_title("Density, with the curve it estimates");
    ax.axis(AxisName::Y).set_label("density");
    ax.legend();

    // NOTE: Bins of the same width on a log scale, each spanning one factor
    let ax = &mut axes[3];
    let sizes: Vec<f64> = normal(3000, 1.0, 0.6)
        .into_iter()
        .map(|v| 10f64.powf(v))
        .collect();
    ax.histogram(sizes)
        .bins(Bins::Count {
            count: 25,
            scale: Scale::Log,
        })
        .color("tab:green")
        .edgecolor("white");
    ax.axis(AxisName::X)
        .set_scale(Scale::Log)
        .set_label("file size [kB]");
    ax.axis(AxisName::Y).set_label("count");
    ax.set_title("Bins on a log scale");

    let ax = &mut axes[4];
    for (values, label) in [(before.clone(), "before"), (after.clone(), "after")] {
        ax.histogram(values)
            .bins(50)
            .range(140.0, 200.0)
            .statistic(Statistic::Fraction)
            .cumulative(true)
            .orientation(BarOrientation::Horizontal)
            .style(HistogramStyle::Step)
            .linewidth(1.5)
            .label(label);
    }
    ax.set_title("Cumulative steps, horizontal");
    ax.axis(AxisName::X).set_label("fraction at or below");
    ax.axis(AxisName::Y).set_label("height [cm]");
    ax.legend().location(LegendLocation::LowerRight);

    // NOTE: Points (x[k], y[k]) in a grid of bins, a bar on each bin with
    // points in it
    let x = normal(3000, 0.0, 1.0);
    let y: Vec<f64> = x
        .iter()
        .zip(normal(3000, 0.0, 0.6))
        .map(|(x, noise)| 0.8 * x + noise)
        .collect();
    let ax = &mut axes[2];
    ax.histogram3d(x, y)
        .bins(12)
        .x_range(-3.0, 3.0)
        .y_range(-3.0, 3.0)
        .colormap("viridis");
    ax.colorbar(0).set_label("count");
    ax.set_title("3D histogram of two variables");
    ax.axis(AxisName::X).set_label("x");
    ax.axis(AxisName::Y).set_label("y");

    // NOTE: Bins set along each axis on its own, as a fraction of all
    let ax = &mut axes[5];
    ax.histogram3d(before, after)
        .x_bins(6)
        .y_bins(vec![150.0, 170.0, 175.0, 180.0, 200.0])
        .statistic(Statistic::Fraction)
        .size(1.0)
        .color("tab:orange")
        .edgecolor("black");
    ax.set_title("Bins set along x and y apart");
    ax.axis(AxisName::X).set_label("before [cm]");
    ax.axis(AxisName::Y).set_label("after [cm]");
    ax.axis(AxisName::Z).set_label("fraction");

    std::fs::create_dir_all("examples/output")?;
    fig.save("examples/output/histogram.svg")?;
    fig.save("examples/output/histogram.png")?;
    Ok(())
}
