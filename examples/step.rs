//! Step plots: lines that hold their value between points, in 2D and 3D.
//! The 3D plot turns slowly when the SVG output is opened in a browser, or
//! the AVIF output is shown. Run with `cargo run --example step`.

use sakz::prelude::*;

fn main() -> sakz::Result<()> {
    let mut fig = Figure::new();
    fig.set_size_inches(12.0, 5.0);
    fig.set_title("sakz step plots").fontsize(16.0);
    let axes = fig.subplots(1, 2);

    // NOTE: The same points, stepping where each `Steps` says, over the
    // points joined straight
    let ax = &mut axes[0];
    let x: Vec<f64> = (0..14).map(f64::from).collect();
    let gray = Color::parse("0.7")?;
    for (offset, steps, name, color) in [
        (2.0, Steps::Pre, "pre", "C0"),
        (1.0, Steps::Mid, "mid", "C1"),
        (0.0, Steps::Post, "post", "C2"),
    ] {
        let y: Vec<f64> = x.iter().map(|x| (x / 2.0).sin() + offset).collect();
        ax.line(x.clone(), y.clone())
            .color(gray)
            .linestyle(Dash::Dashed)
            .marker("o")
            .markersize(4.0);
        ax.step(x.clone(), y)
            .steps(steps)
            .color(Color::parse(color)?)
            .label(format!("where='{name}'"));
    }
    ax.legend().location(LegendLocation::LowerLeft);
    ax.axis(AxisName::X).set_label("$x$");
    ax.axis(AxisName::Y).set_label("$y$");
    ax.set_title("Where the value changes");

    // NOTE: A step plot of counts in each month, one behind another for each
    // year; z steps along the path through (x, y)
    let ax = &mut axes[1];
    let months: Vec<f64> = (1..=12).map(f64::from).collect();
    for year in 0..4 {
        let year = f64::from(year);
        let counts: Vec<f64> = months
            .iter()
            .map(|month| 5.0 + 3.0 * ((month + 2.0 * year) / 2.0).sin() + year)
            .collect();
        ax.step3d(months.clone(), vec![year; months.len()], counts)
            .steps(Steps::Mid);
    }
    ax.axis(AxisName::X).set_label("month");
    ax.axis(AxisName::Y).set_label("year");
    ax.axis(AxisName::Z).set_label("count");
    ax.set_title("Steps in 3D");

    std::fs::create_dir_all("examples/output")?;
    fig.save("examples/output/step.svg")?;
    fig.save("examples/output/step.png")?;
    fig.save("examples/output/step.avif")?;
    Ok(())
}
