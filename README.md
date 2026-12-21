# sakz

[![Test status](https://img.shields.io/github/actions/workflow/status/KaoruNishikawa/sakz/test.yml?branch=main&logo=github&label=Test&style=flat-square)](https://github.com/KaoruNishikawa/sakz/actions)
[![crates.io](https://img.shields.io/crates/v/sakz?logo=rust&style=flat-square)](https://crates.io/crates/sakz)
[![PyPI](https://img.shields.io/pypi/v/sakz?logo=pypi&logoColor=white&style=flat-square)](https://pypi.org/project/sakz/)
![License](https://img.shields.io/crates/l/sakz?style=flat-square)

Fast and simple plotting library.

## Installation

```shell
cargo add sakz
```

```shell
# If you're using pip:
pip install sakz

# If you're using poetry:
poetry add sakz

# If you're using uv:
uv add sakz
```

## Usage

### Python

The API follows matplotlib's names, with one rule of its own: positional arguments are the data, and keyword arguments how it is drawn.

```python
import random

import sakz

x = [random.uniform(0, 10) for _ in range(100)]
y = [random.uniform(0, 10) for _ in range(100)]

fig, ax = sakz.subplots(figsize=(6, 4))
sc = ax.scatter(x, y, c=y, s=40, cmap="viridis", edgecolors="k", label="samples")
ax.plot([0, 10], [0, 10], fmt="k--", label="y = x")  # a matplotlib format string
fig.colorbar(sc, label="y")
ax.set_xlabel("x")
ax.legend(loc="upper left")
fig.savefig("scatter.png")  # or .svg, .pdf, .jpg, .webp
```

Pass `x, y, z` to `plot` or `scatter` for a 3D plot. In SVG output, it rotates slowly.

In Jupyter, figures are shown as SVG, or as PNG when the SVG would be larger than 1 MB. Use `sakz.preview_format("svg")` or `sakz.preview_format("png")` to always use one format, or `sakz.preview_format("auto", max_svg_bytes=...)` to change the limit.

### Rust

```rust
use sakz::prelude::*;

fn main() -> sakz::Result<()> {
    let x: Vec<f64> = (0..100).map(|i| i as f64 / 10.0).collect();
    let y: Vec<f64> = x.iter().map(|x| x.sin()).collect();

    let mut fig = Figure::new();
    let ax = &mut fig.subplots(1, 1)[0];
    ax.scatter(x, y.clone())
        .values(y)
        .cmap("plasma")
        .marker("^")
        .label("sin");
    ax.plot(vec![0.0, 10.0], vec![0.0, 0.0])
        .color("gray")
        .linestyle(Dash::Dashed);
    ax.colorbar(0).set_label("value");
    ax.legend();
    fig.save("scatter.png")
}
```

More examples are in [`examples/`](examples). Run the Rust ones with `cargo run --example line`, and the Python ones with `uv run python examples/line.py`.

## Development

The Python package is built with [maturin](https://www.maturin.rs) through [uv](https://docs.astral.sh/uv/):

```shell
uv sync            # build the extension and install it with the dev tools
uv run pytest      # Python tests
cargo test         # Rust tests
uv run --group benchmark python benchmarks/scatter.py  # time sakz against matplotlib
```

Both Cargo (`.cargo/config.toml`) and uv (`pyproject.toml`) only resolve to package versions published at least a week ago.

---

This library is using [Semantic Versioning](https://semver.org).
