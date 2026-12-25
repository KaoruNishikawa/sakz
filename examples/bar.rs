//! Bar plots: bars of categories side by side, stacked and horizontal, and
//! 3D bars over a grid. The 3D bars turn slowly when the SVG output is
//! opened in a browser. Run with `cargo run --example bar`.

use sakz::prelude::*;

const FRUITS: [&str; 4] = ["apple", "banana", "cherry", "grape"];

fn main() -> sakz::Result<()> {
    let mut fig = Figure::new();
    fig.set_size_inches(12.0, 9.0);
    // NOTE: Turning with CSS makes the SVG a fraction of the size, for
    // Chromium and Firefox browsers
    fig.set_animation(Animation::Css);
    fig.set_title("sakz bar plots").fontsize(16.0);
    let axes = fig.subplots(2, 2);

    // NOTE: Categories get positions 0, 1, 2, ... on the axis, which labels
    // them; offsets put the series side by side
    let ax = &mut axes[0];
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
    ax.set_title("Side by side");
    ax.axis(AxisName::Y).set_label("sales");
    ax.legend().location(LegendLocation::UpperRight);

    // NOTE: Each series starts on the top of the ones below
    let ax = &mut axes[1];
    let x = ax.axis(AxisName::X).category_positions(FRUITS);
    let mut bottoms = vec![0.0; FRUITS.len()];
    for (region, sales) in [
        ("north", [5.0, 3.0, 2.0, 4.0]),
        ("south", [4.0, 2.0, 1.0, 3.0]),
        ("west", [3.0, 4.0, 1.0, 4.0]),
    ] {
        ax.bar(x.clone(), sales)
            .bottoms(bottoms.clone())
            .edgecolor("white")
            .label(region);
        for (bottom, s) in bottoms.iter_mut().zip(sales) {
            *bottom += s;
        }
    }
    ax.set_title("Stacked");
    ax.legend();

    let ax = &mut axes[2];
    let y = ax
        .axis(AxisName::Y)
        .category_positions(["Rust", "Python", "C++", "Julia"]);
    ax.barh(y, vec![9.1, 8.4, 6.2, 5.0]).width(0.6).colors([
        "tab:orange",
        "tab:blue",
        "tab:gray",
        "tab:purple",
    ]);
    ax.set_title("Horizontal, a color for each bar");
    ax.axis(AxisName::X).set_label("score");

    // NOTE: z has a row for each y, with a height for each x
    let ax = &mut axes[3];
    let x: Vec<f64> = (0..6).map(f64::from).collect();
    let y: Vec<f64> = (0..4).map(f64::from).collect();
    let z: Vec<Vec<f64>> = y
        .iter()
        .map(|j| {
            x.iter()
                .map(|i| 2.0 + (i / 2.0).sin() * (j / 2.0).cos() * 2.0 + j * 0.5)
                .collect()
        })
        .collect();
    ax.bar3d(x, y, z).width(0.7).depth(0.7).colormap("viridis");
    ax.colorbar(0).set_label("height");
    ax.set_title("3D bars over a grid");
    ax.axis(AxisName::X).set_label("x");
    ax.axis(AxisName::Y).set_label("y");
    ax.axis(AxisName::Z).set_label("z");

    std::fs::create_dir_all("examples/output")?;
    fig.save("examples/output/bar.svg")?;
    fig.save("examples/output/bar.png")?;
    Ok(())
}
