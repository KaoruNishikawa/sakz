//! Scatter plots: cycled colors, log scales, colors and sizes by value,
//! markers, and 3D scatter plots, which turn slowly when the SVG output is
//! opened in a browser. Run with `cargo run --example scatter`.

use rand::Rng;
use sakz::prelude::*;
use sakz::SubplotLayout;

fn main() -> sakz::Result<()> {
    let mut rng = rand::thread_rng();
    let mut random =
        |n: usize, max: f64| -> Vec<f64> { (0..n).map(|_| rng.gen_range(0.0..max)).collect() };

    let mut fig = Figure::new();
    fig.set_size_inches(15.0, 9.0);
    // NOTE: Turning with CSS makes the SVG a fraction of the size, for
    // Chromium and Firefox browsers
    fig.set_animation(Animation::Css);
    fig.set_title("sakz scatter plots").fontsize(16.0);
    // NOTE: Room between the rows for the x labels
    fig.subplots_adjust(SubplotLayout {
        row_spacing: 0.35,
        ..SubplotLayout::default()
    });
    let axes = fig.subplots(2, 3);

    let ax = &mut axes[0];
    ax.scatter(random(100, 10.0), random(100, 10.0))
        .label("first");
    ax.scatter(random(100, 10.0), random(100, 10.0))
        .label("second")
        .size(16.0)
        .marker("s");
    ax.set_title("Cycled colors and a legend");
    ax.axis(AxisName::X).set_label("x");
    ax.axis(AxisName::Y).set_label("y");
    ax.grid(true);
    ax.legend();

    let ax = &mut axes[1];
    let x: Vec<f64> = random(200, 4.0)
        .into_iter()
        .map(|e| 10f64.powf(e - 1.0))
        .collect();
    let y: Vec<f64> = x.iter().map(|v| v * v * 1e4).collect();
    ax.scatter(x, y).label("y = 10⁴x²").marker("x");
    ax.axis(AxisName::X).set_scale(Scale::Log);
    ax.axis(AxisName::Y).set_scale(Scale::Log);
    ax.set_title("Log scales");
    ax.axis(AxisName::X).set_label("x");
    ax.legend().location(LegendLocation::UpperLeft);

    let ax = &mut axes[2];
    let (x, y) = (random(150, 1.0), random(150, 1.0));
    let distance: Vec<f64> = x
        .iter()
        .zip(&y)
        .map(|(x, y)| ((x - 0.5f64).powi(2) + (y - 0.5f64).powi(2)).sqrt())
        .collect();
    let sizes: Vec<f64> = distance.iter().map(|d| 20.0 + 400.0 * d * d).collect();
    ax.scatter(x, y)
        .values(distance)
        .colormap("plasma")
        .sizes(sizes)
        .alpha(0.7)
        .edgecolor("black")
        .linewidth(0.5);
    ax.set_title("Colors and sizes by value");
    ax.set_aspect(Aspect::Equal);
    ax.colorbar(0).set_label("distance from center");

    let ax = &mut axes[3];
    let markers = [
        "o", ".", "s", "D", "d", "^", "v", "<", ">", "p", "h", "H", "8", "*", "P", "X", "+", "x",
        "|", "_", "1", "2", "3", "4",
    ];
    for (i, marker) in markers.iter().enumerate() {
        let (col, row) = ((i % 6) as f64, (i / 6) as f64);
        ax.scatter(vec![col], vec![-row])
            .marker(*marker)
            .size(200.0)
            .color("tab:blue");
    }
    ax.set_title("Markers");
    ax.set_margins(0.15, 0.2);
    ax.axis(AxisName::X).set_visible(false);
    ax.axis(AxisName::Y).set_visible(false);
    ax.set_frame_on(false);

    // NOTE: With z values, the axes are 3D; in SVG output they turn
    let ax = &mut axes[4];
    let t: Vec<f64> = (0..200).map(|i| i as f64 * 0.08).collect();
    let x: Vec<f64> = t.iter().map(|t| t.cos()).collect();
    let y: Vec<f64> = t.iter().map(|t| t.sin()).collect();
    ax.scatter3d(x, y, t.clone())
        .values(t)
        .colormap("viridis")
        .size(20.0)
        .edgecolor("none");
    ax.set_title("A 3D helix, colored by height");
    ax.axis(AxisName::X).set_label("x");
    ax.axis(AxisName::Y).set_label("y");
    ax.axis(AxisName::Z).set_label("z");
    ax.colorbar(0).set_label("height");

    let ax = &mut axes[5];
    for (center, label) in [(2.0, "near"), (6.0, "far")] {
        let mut cluster =
            || -> Vec<f64> { random(60, 2.0).into_iter().map(|v| v + center).collect() };
        let (x, y, z) = (cluster(), cluster(), cluster());
        ax.scatter3d(x, y, z).label(label);
    }
    ax.set_title("3D, cycled colors and a legend");
    ax.legend().location(LegendLocation::UpperLeft);

    std::fs::create_dir_all("examples/output")?;
    fig.save("examples/output/scatter.svg")?;
    fig.save("examples/output/scatter.png")?;
    Ok(())
}
