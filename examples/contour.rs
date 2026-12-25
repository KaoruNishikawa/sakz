//! Contour plots: lines at levels of a field, bands of color between them,
//! and lines lifted to their levels in 3D. The 3D plot turns slowly when the
//! SVG output is opened in a browser. Run with
//! `cargo run --example contour`.

use sakz::prelude::*;

/// Two hills and a hollow.
fn field(x: f64, y: f64) -> f64 {
    let bump = |cx: f64, cy: f64, width: f64| {
        (-((x - cx).powi(2) + (y - cy).powi(2)) / (2.0 * width * width)).exp()
    };
    bump(-1.0, 0.5, 0.8) + 0.7 * bump(1.2, -0.4, 0.6) - 0.5 * bump(0.3, 1.6, 0.5)
}

fn main() -> sakz::Result<()> {
    let n = 80;
    let at = |i: usize| -3.0 + 6.0 * i as f64 / (n - 1) as f64;
    let x: Vec<f64> = (0..n).map(at).collect();
    let y: Vec<f64> = x.iter().map(|v| v * 0.75).collect();
    // NOTE: values has a row for each y, with a value for each x
    let values: Vec<Vec<f64>> = y
        .iter()
        .map(|&y| x.iter().map(|&x| field(x, y)).collect())
        .collect();

    let mut fig = Figure::new();
    fig.set_size_inches(12.0, 9.0);
    // NOTE: Turning with CSS makes the SVG a fraction of the size, for
    // Chromium and Firefox browsers
    fig.set_animation(Animation::Css);
    fig.set_title("sakz contour plots").fontsize(16.0);
    let axes = fig.subplots(2, 2);

    let ax = &mut axes[0];
    ax.contour(x.clone(), y.clone(), values.clone());
    ax.colorbar(0).set_label("height");
    ax.set_title("Lines at round levels");

    // NOTE: Lines in one color drawn over the bands, at the same levels
    let ax = &mut axes[1];
    let levels: Vec<f64> = (-4..=10).map(|k| f64::from(k) * 0.1).collect();
    ax.contour(x.clone(), y.clone(), values.clone())
        .levels(levels.clone())
        .style(ContourStyle::Filled)
        .colormap("RdBu_r")
        .color_range(-1.0, 1.0);
    ax.contour(x.clone(), y.clone(), values.clone())
        .levels(levels)
        .color("black")
        .linewidth(0.5);
    ax.colorbar(0).set_label("height");
    ax.set_title("Bands, with lines over them");

    // NOTE: Values set to NaN leave a hole
    let ax = &mut axes[2];
    let holed: Vec<Vec<f64>> = y
        .iter()
        .zip(&values)
        .map(|(&y, row)| {
            x.iter()
                .zip(row)
                .map(|(&x, &v)| {
                    if (x - 1.8).powi(2) + (y - 1.2).powi(2) < 0.5 {
                        f64::NAN
                    } else {
                        v
                    }
                })
                .collect()
        })
        .collect();
    ax.contour(x.clone(), y.clone(), holed)
        .levels(12)
        .style(ContourStyle::Filled)
        .colormap("magma");
    ax.colorbar(0);
    ax.set_aspect(Aspect::Equal);
    ax.set_title("Missing values leave a hole");

    let ax = &mut axes[3];
    ax.contour3d(x, y, values).levels(12).colormap("viridis");
    ax.axis(AxisName::X).set_label("x");
    ax.axis(AxisName::Y).set_label("y");
    ax.axis(AxisName::Z).set_label("height");
    ax.set_title("Lines lifted to their levels");

    std::fs::create_dir_all("examples/output")?;
    fig.save("examples/output/contour.svg")?;
    fig.save("examples/output/contour.png")?;
    Ok(())
}
