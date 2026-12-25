//! Heatmaps: values of categories written in their cells, a dense field
//! drawn as an image, and 3D heatmaps over a grid in space. The 3D heatmaps
//! turn slowly when the SVG output is opened in a browser. Run with
//! `cargo run --example heatmap`.

use sakz::prelude::*;

const MONTHS: [&str; 6] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun"];
const CITIES: [&str; 4] = ["Sapporo", "Tokyo", "Osaka", "Naha"];
const TEMPERATURES: [[f64; 6]; 4] = [
    [-3.2, -2.7, 1.1, 7.3, 13.0, 17.0],
    [5.4, 6.1, 9.4, 14.3, 18.8, 21.9],
    [6.2, 6.9, 10.0, 15.3, 20.0, 23.6],
    [17.3, 17.5, 19.1, 21.5, 24.2, 27.2],
];

fn main() -> sakz::Result<()> {
    let mut fig = Figure::new();
    fig.set_size_inches(12.0, 9.0);
    // NOTE: Turning with CSS makes the SVG a fraction of the size, for
    // Chromium and Firefox browsers
    fig.set_animation(Animation::Css);
    fig.set_title("sakz heatmaps").fontsize(16.0);
    let axes = fig.subplots(2, 2);

    // NOTE: Categories get positions 0, 1, 2, ... on the axis, which labels
    // them; values has a row for each y, with a value for each x
    let ax = &mut axes[0];
    let x = ax.axis(AxisName::X).category_positions(MONTHS);
    let y = ax.axis(AxisName::Y).category_positions(CITIES);
    let values: Vec<Vec<f64>> = TEMPERATURES.iter().map(|row| row.to_vec()).collect();
    ax.heatmap(x, y, values)
        .colormap("coolwarm")
        .edgecolor("white")
        .linewidth(2.0)
        .annotate(true)
        .decimals(1);
    ax.colorbar(0).set_label("mean temperature (°C)");
    ax.set_title("Values written in their cells");

    // NOTE: Drawn into pixels, so the SVG holds one image instead of 40000
    // cells
    let ax = &mut axes[1];
    let n = 200;
    let at = |i: usize| -3.0 + 6.0 * i as f64 / (n - 1) as f64;
    let x: Vec<f64> = (0..n).map(at).collect();
    let values: Vec<Vec<f64>> = x
        .iter()
        .map(|y| {
            x.iter()
                .map(|x| (3.0 * (x * x + y * y).sqrt()).sin() * (-(x * x + y * y) / 6.0).exp())
                .collect()
        })
        .collect();
    ax.heatmap(x.clone(), x, values)
        .colormap("magma")
        .rasterize(true);
    ax.colorbar(0);
    ax.set_aspect(Aspect::Equal);
    ax.set_title("A dense field, drawn as an image");

    // NOTE: values has a layer for each z, each with a row for each y
    let grid: Vec<f64> = (0..6).map(f64::from).collect();
    let blob = |x: f64, y: f64, z: f64| {
        let d = |v: f64| (v - 2.5) * (v - 2.5);
        (-(d(x) + d(y) + d(z)) / 6.0).exp()
    };
    let values: Vec<Vec<Vec<f64>>> = grid
        .iter()
        .map(|z| {
            grid.iter()
                .map(|y| grid.iter().map(|x| blob(*x, *y, *z)).collect())
                .collect()
        })
        .collect();

    let ax = &mut axes[2];
    ax.heatmap3d(grid.clone(), grid.clone(), grid.clone(), values.clone())
        .size(0.5);
    ax.colorbar(0).set_label("density");
    ax.set_title("A 3D heatmap");

    // NOTE: Cells set to NaN are left empty
    let ax = &mut axes[3];
    let shell: Vec<Vec<Vec<f64>>> = values
        .iter()
        .map(|layer| {
            layer
                .iter()
                .map(|row| {
                    row.iter()
                        .map(|&v| if v > 0.3 { v } else { f64::NAN })
                        .collect()
                })
                .collect()
        })
        .collect();
    ax.heatmap3d(grid.clone(), grid.clone(), grid, shell)
        .size(0.9)
        .colormap("plasma")
        .edgecolor("black")
        .linewidth(0.3);
    ax.colorbar(0).set_label("density");
    ax.set_title("Only the cells above 0.3");
    for ax in &mut axes[2..] {
        ax.axis(AxisName::X).set_label("x");
        ax.axis(AxisName::Y).set_label("y");
        ax.axis(AxisName::Z).set_label("z");
    }

    std::fs::create_dir_all("examples/output")?;
    fig.save("examples/output/heatmap.svg")?;
    fig.save("examples/output/heatmap.png")?;
    Ok(())
}
