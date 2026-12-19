use sakz::prelude::*;

fn main() -> sakz::Result<()> {
    // NOTE: A helix, colored by height
    let t: Vec<f64> = (0..200).map(|i| i as f64 * 0.08).collect();
    let x: Vec<f64> = t.iter().map(|t| t.cos()).collect();
    let y: Vec<f64> = t.iter().map(|t| t.sin()).collect();

    let mut fig = Figure::new();
    let ax = fig.gca();
    ax.scatter3d(x, y, t.clone())
        .values(t)
        .cmap("viridis")
        .size(20.0)
        .edgecolor("none");
    ax.set_title("3D scatter, turning in SVG");
    ax.set_xlabel("x");
    ax.set_ylabel("y");
    ax.set_zlabel("z");
    ax.colorbar().set_label("height");

    std::fs::create_dir_all("examples/output")?;
    fig.save("examples/output/scatter3d.svg")?;
    fig.save("examples/output/scatter3d.png")?;
    Ok(())
}
