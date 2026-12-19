use rand::Rng;
use sakz::prelude::*;

fn main() -> sakz::Result<()> {
    let mut rng = rand::thread_rng();
    let mut random =
        |n: usize, max: f64| -> Vec<f64> { (0..n).map(|_| rng.gen_range(0.0..max)).collect() };

    let mut fig = Figure::new();
    fig.set_size_inches(10.0, 4.0);
    fig.suptitle("sakz scatter plots");
    let axes = fig.subplots(1, 2);

    let ax = &mut axes[0];
    ax.scatter(random(100, 10.0), random(100, 10.0))
        .label("first");
    ax.scatter(random(100, 10.0), random(100, 10.0))
        .label("second")
        .size(16.0);
    ax.set_title("Linear");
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
    ax.scatter(x, y).label("y = 10⁴x²");
    ax.set_xscale(Scale::Log).set_yscale(Scale::Log);
    ax.set_title("Log-log");
    ax.set_xlabel("x");
    ax.legend().loc(LegendLoc::UpperLeft);

    std::fs::create_dir_all("examples/output")?;
    fig.save("examples/output/scatter.svg")?;
    fig.save("examples/output/scatter.png")?;
    Ok(())
}
