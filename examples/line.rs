use sakz::prelude::*;

fn main() -> sakz::Result<()> {
    let mut fig = Figure::new();
    fig.set_size_inches(12.0, 9.0);
    // NOTE: Turning with CSS makes the SVG a fraction of the size, for
    // Chromium and Firefox browsers
    fig.set_animation(Animation::Css);
    fig.set_title("sakz line plots").fontsize(16.0);
    let axes = fig.subplots(2, 2);

    // NOTE: Format strings set the color, line style and marker at once
    let ax = &mut axes[0];
    let x: Vec<f64> = (0..64).map(|i| i as f64 * 0.1).collect();
    ax.line(x.clone(), x.iter().map(|v| v.sin()).collect::<Vec<_>>())
        .label("sin");
    ax.line(x.clone(), x.iter().map(|v| v.cos()).collect::<Vec<_>>())
        .format("--".parse()?)
        .label("cos");
    let every4: Vec<f64> = x.iter().copied().step_by(4).collect();
    ax.line(
        every4.clone(),
        every4.iter().map(|v| v.sin() * v.cos()).collect::<Vec<_>>(),
    )
    .format("ko".parse()?)
    .label("sin·cos");
    ax.set_title("Format strings and a legend");
    ax.grid(true);
    ax.legend().location(LegendLocation::LowerLeft);

    let ax = &mut axes[1];
    let styles = [Dash::Solid, Dash::Dashed, Dash::Dotted, Dash::DashDot];
    let codes = ["-", "--", ":", "-."];
    let markers = [
        Marker::Circle,
        Marker::Square,
        Marker::TriangleUp,
        Marker::Diamond,
    ];
    for (i, ((dash, code), marker)) in styles.into_iter().zip(codes).zip(markers).enumerate() {
        let i = i as f64;
        ax.line(vec![0.0, 1.0, 2.0, 3.0], vec![i, i + 0.5, i, i + 0.5])
            .linestyle(dash)
            .linewidth(1.0 + i)
            .marker(marker)
            .markerfacecolor("white")
            .label(format!("'{code}', width {}", 1.0 + i));
    }
    ax.set_title("Line styles, widths and markers");
    ax.axis(AxisName::Y).set_limits(-0.25, 4.75);
    ax.legend()
        .location(LegendLocation::UpperLeft)
        .fontsize(9.0);

    // NOTE: The line breaks where values are NaN, or not positive on a log scale
    let ax = &mut axes[2];
    let x: Vec<f64> = (0..40).map(|i| 1.0 + i as f64 * 0.25).collect();
    let y: Vec<f64> = x
        .iter()
        .enumerate()
        .map(|(i, v)| {
            if (12..16).contains(&i) {
                f64::NAN
            } else {
                v.exp()
            }
        })
        .collect();
    ax.line(x, y).marker(".").label("eˣ, with a gap");
    ax.axis(AxisName::Y).set_scale(Scale::Log);
    ax.set_title("A gap on a log scale");
    ax.legend().location(LegendLocation::UpperLeft);

    // NOTE: With z values, the axes are 3D; in SVG output they turn
    let ax = &mut axes[3];
    let t: Vec<f64> = (0..300).map(|i| i as f64 * 0.05).collect();
    ax.line3d(
        t.iter().map(|v| v.cos()).collect::<Vec<_>>(),
        t.iter().map(|v| v.sin()).collect::<Vec<_>>(),
        t.clone(),
    )
    .color("tab:purple");
    ax.set_title("A 3D line");
    ax.axis(AxisName::X).set_label("x");
    ax.axis(AxisName::Y).set_label("y");
    ax.axis(AxisName::Z).set_label("z");

    std::fs::create_dir_all("examples/output")?;
    fig.save("examples/output/line.svg")?;
    fig.save("examples/output/line.png")?;
    Ok(())
}
