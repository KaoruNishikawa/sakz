# sakz

[![Test status](https://img.shields.io/github/actions/workflow/status/KaoruNishikawa/sakz/test.yml?branch=main&logo=github&label=Test&style=flat-square)](https://github.com/KaoruNishikawa/sakz/actions)
[![crates.io](https://img.shields.io/crates/v/sakz?logo=rust&style=flat-square)](https://crates.io/crates/sakz)
[![PyPI](https://img.shields.io/pypi/v/sakz?logo=pypi&logoColor=white&style=flat-square)](https://pypi.org/project/sakz/)
![License](https://img.shields.io/crates/l/sakz?style=flat-square)

Fast and simple plotting library, for 2D plots and 3D plots that turn.

<!-- NOTE: Absolute URLs, so that the images also show on PyPI and crates.io.
     The 3D plots are SVG, in which they turn; SVG shown as an image uses the viewer's fonts -->
<p align="center">
<a href="https://github.com/KaoruNishikawa/sakz/blob/main/examples/gallery.py"><img src="https://raw.githubusercontent.com/KaoruNishikawa/sakz/main/docs/images/gallery_2d.png" alt="2D plots: lines, scatter, bars, histograms, a heatmap and a stream plot" width="100%"></a>
<a href="https://github.com/KaoruNishikawa/sakz/blob/main/examples/gallery.py"><img src="https://raw.githubusercontent.com/KaoruNishikawa/sakz/main/docs/images/gallery_3d.svg" alt="3D plots that turn: line and scatter, a surface with a mesh, contour lines, bars, box plots and a heatmap" width="100%"></a>
<a href="https://github.com/KaoruNishikawa/sakz/blob/main/examples/tikz.py"><img src="https://raw.githubusercontent.com/KaoruNishikawa/sakz/main/docs/images/tikz.png" alt="A state machine and a unit circle, drawn with sakz.tikz" width="70%"></a>
</p>

Each picture links to the example that draws it. The 3D plots turn as they do in SVG output.

3D is supported throughout. Lines, step plots, scatter plots, bars, histograms, box plots, heatmaps, contour lines, quiver plots and stream plots all have a 3D form, and surfaces and meshes are 3D only. Faces and lines are drawn from back to front as the view turns, so nearer ones hide those behind, and a mesh or contour lines over a surface are drawn among its faces. In SVG output, 3D plots turn slowly by CSS animation, with no script, so they turn wherever SVG is shown: in browsers, in Jupyter and on GitHub. Saved as AVIF, they turn in an animated image, which plays smoothly in any browser, however much is drawn.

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

The API follows matplotlib's names, with one rule of its own: positional arguments are the data, and keyword arguments how it is drawn. Line plots are drawn with `line`, which is matplotlib's `plot`.

```python
import random

import sakz

x = [random.uniform(0, 10) for _ in range(100)]
y = [random.uniform(0, 10) for _ in range(100)]

fig, ax = sakz.subplots(size=(6, 4))
sc = ax.scatter(x, y, values=y, size=40, colormap="viridis", edgecolors="k", label="samples")
ax.line([0, 10], [0, 10], format="k--", label="y = x")  # a matplotlib format string
ax.step([0, 5, 10], [2, 6, 4], where="post")             # or "pre", the default, or "mid"
fig.colorbar(sc, label="y")
ax.set_label(x="x")
ax.legend(location="upper left")
fig.save("scatter.png")  # or .svg, .pdf, .jpg, .webp, .avif
```

Pass `x, y, z` to `line` or `scatter` for a 3D plot; see [3D plots](#3d-plots).

Scatter plots of many points are drawn into pixels for PNG, JPEG and WebP output. Pass `rasterize=True` to draw them so in SVG and PDF too: the file is much smaller and faster to make, while the axes and text stay vector.

Bars take numbers or names of categories as positions. `bottom=` stacks them, and `offset=` puts series side by side. `bar3d` shows a value for each point of a grid, with `z` given as rows, one for each y:

```python
ax.bar(["apple", "banana"], [3, 5], width=0.4, offset=-0.2, label="2024")
ax.bar(["apple", "banana"], [4, 2], width=0.4, offset=0.2, label="2025")
ax3d.bar3d([0, 1, 2], [0, 1], [[1, 2, 3], [4, 5, 6]], colormap="viridis")
```

`heatmap` colors a grid of cells by their values, given as rows, one for each y. `annotate=True` writes the values in the cells. Pass `x, y, z` before the values for a 3D heatmap, of boxes in a grid in space:

```python
ax.heatmap(["Mon", "Tue", "Wed"], ["AM", "PM"], [[1, 2, 3], [4, 5, 6]], annotate=True)
ax3d.heatmap([0, 1], [0, 1], [0, 1], values, size=0.5)  # values[k][j][i] at (x[i], y[j], z[k])
```

`histogram` sorts values into bins: a number of bins, spaced evenly over the range of the data or `range=`, or their edges. `bin_scale="log"` spaces them evenly on a log scale. `statistic=` is `"count"`, `"fraction"` or `"density"`, and `style=` is `"bars"`, `"filled"` or `"step"`. Pass `x, y` for a 3D histogram, of 3D bars over a grid of bins:

```python
ax.histogram(values, bins=30, statistic="density", alpha=0.5, label="samples")
ax.histogram(sizes, bins=[1, 10, 100, 1000], cumulative=True, style="step")
print(ax.histogram(values).get_heights())  # the height of each bin
ax3d.histogram(x, y, bins=12, colormap="viridis")  # or x_bins=..., y_bins=... for each axis
```

`boxplot` draws a box for each set of values, from the first to the third quartile, with a line at the median, whiskers out to the farthest values within 1.5 interquartile ranges, and the outliers past them. `whiskers=` is another number of interquartile ranges, `"extremes"`, or `(low, high)` percentiles. Pass `x, y` and sets in rows for a 3D box plot, of a box at each point of a grid:

```python
ax.boxplot(["Mon", "Tue", "Wed"], [waits_mon, waits_tue, waits_wed])
ax.boxplot(samples, orientation="horizontal", whiskers=(5, 95))
print(ax.boxplot(samples).get_statistics())  # the median, quartiles, whiskers and outliers of each box
ax3d.boxplot(x, y, datasets)  # datasets[j][i] at (x[i], y[j])
```

`contour` draws lines where values on a grid, given as rows as for `heatmap`, cross each level: a number of levels at round values, or the levels themselves. `style="filled"` fills bands of color between them instead. `contour3d` lifts each line to its level in 3D:

```python
ax.contour(x, y, values, levels=10, colormap="viridis")
ax.contour(x, y, values, levels=[0, 0.5, 1], style="filled")
ax3d.contour3d(x, y, values, levels=12)
```

`quiver` draws an arrow along a vector at each point, and `streamplot` lines that follow the vectors on a grid, spread evenly with an arrowhead halfway along each, as in matplotlib. Both color everything in one color, or through a `colormap` by how long the vectors are, or by `values`. Given `x, y, z` and `u, v, w`, they draw in 3D:

```python
ax.quiver(x, y, u, v)                    # arrays of any shape, such as those of numpy.meshgrid
ax.quiver(x, y, u, v, length_scale=0.1)  # arrows 0.1 data units long per unit of the vectors
ax.streamplot(x, y, u, v, density=1.5, colormap="plasma")  # u[j][i] and v[j][i] at (x[i], y[j])
ax3d.streamplot(x, y, z, u, v, w)       # u[k][j][i] at (x[i], y[j], z[k])
```

#### 3D plots

Axes become 3D when given 3D data: `x, y, z` for `line`, `step` and `scatter`, where `step` steps z along the path through `(x, y)`, or the 3D forms of the plots above: `bar3d`, `histogram(x, y)`, `boxplot(x, y, data)`, `heatmap(x, y, z, values)`, `contour3d`, `quiver(x, y, z, u, v, w)` and `streamplot(x, y, z, u, v, w)`. In SVG and AVIF output, they turn slowly around the vertical axis. PNG, JPEG, WebP and PDF output show the start of the turn:

```python
ax3d.set_view(elevation=20, azimuth=-45)  # where the view starts, in degrees
ax3d.set_rotation(20, frames=200)         # seconds per turn, negative to turn clockwise, and frames per turn in AVIF
ax3d.set_rotation(None)                   # a still view
fig.save("turning.avif")                  # an animated image of a turn
```

SVG output turns by CSS animation: each shape is written once, and works out its place from the angle the axes turn to, so files stay small and stay vector. It needs CSS `@property` and the functions `sin()`, `mod()` and `abs()`, which Chromium browsers have from version 138, Firefox from version 128 and Safari from version 16.4. Large plots, such as fine surfaces, may turn at a few frames a second, and viewers without CSS, such as Inkscape, draw shapes out of place; save a still SVG with `set_rotation(None)` for them.

AVIF output is an animated image of a turn, encoded by [rav1e](https://github.com/xiph/rav1e): it plays smoothly in any browser however much is drawn, and the image of its first frame shows where animation does not play. The surface example, 1200 by 900 pixels in 120 frames, makes a file of 0.7 MB, in about 15 seconds.

`surface` draws a face between each four neighboring points of heights on a grid, shaded by the light in one color, or colored by height through a colormap.

`mesh` draws lines between the same points. Over a surface of the same grid, they are the edges of its faces: surfaces and meshes are drawn together from back to front, so the surface hides the lines behind it. `strides=` draws only every so many lines, while each still passes through every point along it, so a fine surface keeps its colors under a sparser mesh:

```python
ax3d.surface(x, y, z, colormap="viridis")
ax3d.mesh(x, y, z, strides=4, color="black", linewidth=0.4)  # or strides=(4, 2): lines at every 4th point of x, and every 2nd of y
```

Contour lines of the same heights lie on a surface in the same way, which hides those behind it:

```python
ax3d.surface(x, y, z, colormap="magma")
ax3d.contour3d(x, y, z, levels=10, color="white")
```

Text between dollar signs is math, as in matplotlib: `ax.set_label(y=r"$\frac{\Delta V}{V_0}$")` or `label=r"speed $v$ [m/s]"`. Text with math is typeset whole by [LaTeX-Rust](https://github.com/jscarr64/latex-rust), in the STIX Two Math font, and drawn as outlines, so it looks the same in every format. Write `\$` for a dollar sign. Math that cannot be typeset raises `ValueError`.

In Jupyter, figures are shown as SVG, or as PNG when the SVG would be larger than 1 MB. Use `sakz.preview_format("svg")` or `sakz.preview_format("png")` to always use one format, or `sakz.preview_format("auto", max_svg_bytes=...)` to change the limit.

#### Drawings in the style of TikZ

`sakz.tikz` draws pictures as TikZ does: paths and nodes placed by coordinates in centimeters, saved at their own size.

```python
from sakz.tikz import Canvas, Point, Polar, cycle

c = Canvas()
c.draw(Point(0, 0) -- Point(2, 0) -- Polar(60, 2) -- cycle, fill="blue!20")  # \filldraw[fill=blue!20] ...
a = c.node("A", at=(0, -1), draw=True)                                    # \node[draw] (a) at (0,-1) {A};
b = c.node("B", at=(3, -1), draw=True, shape="circle")
c.draw(a -- b, arrows="->")                                               # \draw[->] (a) -- (b);
c.draw(a.to(b, bend=30), arrows="-stealth", linestyle="dashed")           # to[bend left=30]
c.draw(a.north -- +Point(0, 1) -- ++Point(1, 0))                          # relative coordinates
with c.scope(shift=(5, 0), rotate=30, color="red"):                       # \begin{scope}[...]
    c.draw(Point(0, 0).rectangle_to(Point(2, 1)))
c.save("picture.svg")
```

`--`, `cycle`, `+`, `++` and `|-` (written `| -`) work as in TikZ. The path methods cover the rest: `.horizontal_then_vertical` for `-|`, `.curve_to`, `.to`, `.circle`, `.arc`, `.rectangle_to` and `.grid_to`. Options are keyword arguments, reusable as a `Style`, and colors include TikZ mixes such as `"red!30!blue"`. Use Python's `for` loops for `\foreach`. Formatters such as black and ruff write `a -- b` as `a - -b`, which means the same thing. Keep the TikZ spelling with `# fmt: off`.

Plots go in a picture too, as pgfplots' `axis` does in a `tikzpicture`. `c.add_figure(fig, at=(0, 0), anchor="south west")` puts a figure there at its own size. In a scope, the figure is moved, turned, scaled and slanted along with everything else, text included. A scope's `x_vector` and `y_vector`, like TikZ's `x={(1,-0.2)}`, tilt it onto a plane seen at an angle:

```python
with c.scope(x_vector=(1, -0.2)):                                         # \begin{scope}[x={(1,-0.2)}]
    c.add_figure(fig, anchor="south west")
```

[`examples/tikz_figure.py`](https://github.com/KaoruNishikawa/sakz/blob/main/examples/tikz_figure.py) draws a square wave and its Fourier series this way, on planes stacked along a frequency axis.

Rust has no TikZ-like syntax, but the same pictures can be built from `sakz::artists::drawing`'s `DrawPath`, `Node` and `FigureInset`, and shown with `Figure::from_drawing`; see [`examples/tikz.rs`](https://github.com/KaoruNishikawa/sakz/blob/main/examples/tikz.rs) and [`examples/tikz_figure.rs`](https://github.com/KaoruNishikawa/sakz/blob/main/examples/tikz_figure.rs).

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
        .colormap("plasma")
        .marker("^")
        .label("sin");
    ax.line(vec![0.0, 10.0], vec![0.0, 0.0])
        .color("gray")
        .linestyle(Dash::Dashed);
    ax.colorbar(0).set_label("value");
    ax.legend();
    fig.save("scatter.png")
}
```

More examples are in [`examples/`](https://github.com/KaoruNishikawa/sakz/tree/main/examples). Run the Rust ones with `cargo run --example line`, and the Python ones with `uv run python examples/line.py`.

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
