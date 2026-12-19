use rand::Rng;
use sakz::prelude::*;

fn main() -> sakz::Result<()> {
    let mut rng = rand::thread_rng();
    let mut random = |n: usize| -> Vec<f64> { (0..n).map(|_| rng.gen_range(0.0..10.0)).collect() };

    let mut fig = Figure::new();
    let ax = fig.gca();
    ax.scatter(random(100), random(100)).label("first");
    ax.scatter(random(100), random(100))
        .label("second")
        .size(16.0);

    std::fs::create_dir_all("examples/output")?;
    fig.save("examples/output/scatter.svg")?;
    fig.save("examples/output/scatter.png")?;
    Ok(())
}
