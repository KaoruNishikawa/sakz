use rand::Rng;
use sakz::prelude::*;

fn main() -> sakz::Result<()> {
    let mut rng = rand::thread_rng();
    let mut random =
        |n: usize, max: f64| -> Vec<f64> { (0..n).map(|_| rng.gen_range(0.0..max)).collect() };

    let mut fig = Figure::new();
    fig.set_size_inches(12.0, 9.0);
    fig.suptitle("sakz scatter plots").fontsize(16.0);
    let axes = fig.subplots(2, 2);

    let ax = &mut axes[0];
    ax.scatter(random(100, 10.0), random(100, 10.0))
        .label("first");
    ax.scatter(random(100, 10.0), random(100, 10.0))
        .label("second")
        .size(16.0)
        .marker("s");
    ax.set_title("Cycled colors and a legend");
    ax.set_xlabel("x");
    ax.set_ylabel("y");
    ax.grid(true);
    ax.legend();

    let ax = &mut axes[1];
    let x: Vec<f64> = random(200, 4.0)
        .into_iter()
        .map(|e| 10f64.powf(e - 1.0))
        .collect();
    let y: Vec<f64> = x.iter().map(|v| v * v * 1e4).collect();
    ax.scatter(x, y).label("y = 10⁴x²").marker("x");
    ax.set_xscale(Scale::Log).set_yscale(Scale::Log);
    ax.set_title("Log scales");
    ax.set_xlabel("x");
    ax.legend().loc(LegendLoc::UpperLeft);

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
        .cmap("plasma")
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
    ax.xaxis().set_visible(false);
    ax.yaxis().set_visible(false);

    std::fs::create_dir_all("examples/output")?;
    fig.save("examples/output/scatter.svg")?;
    fig.save("examples/output/scatter.png")?;
    Ok(())
}
