"""Measure graphite texture in stroke interiors. Needs Pillow and NumPy."""
import argparse
import io
import json
from pathlib import Path
import runpy
import tempfile

import numpy as np
from PIL import Image

Server = runpy.run_path(str(Path(__file__).with_name("test-figure-mcp.py")))["Server"]


def study(pdf, server):
    comparison = runpy.run_path(str(Path(__file__).with_name("compare-graphite.py")))
    examples = comparison["EXAMPLES"]
    recipes = []
    for name in ("orchid", "orchid-sketch"):
        path = examples / f"graphite-{name}.json"
        recipes.append(json.loads(path.read_text(encoding="utf8")))
    original, new = recipes
    if new != dict(original, strokes=[dict(s, paper="sketch") for s in original["strokes"]]):
        raise ValueError("Orchid recipes must differ only in paper")
    old, medium = comparison["study"]("medium-flat")
    updated, sketch = comparison["study"]("sketch-flat")
    if updated != [dict(s, paper="sketch") for s in old]:
        raise ValueError("Crossing recipes must differ only in paper")
    if not pdf:
        return
    scan = comparison["reference"](pdf)
    comparison["compare"]("scan", scan)
    comp = server.call("create_composition", name="strong-grain", width=sketch.width,
                       height=sketch.height, background="#FFFFFF")
    server.call("draw_curves", composition_id=comp["composition_id"], units="px",
                strokes=[dict(s, grain=1.0) for s in updated])
    png = server.call("get_canvas", composition_id=comp["composition_id"])
    with Image.open(io.BytesIO(png)) as im:
        strong = im.convert("L")
    for name, image in (("medium", medium), ("sketch", sketch), ("sketch-1", strong)):
        reduced = image.resize(scan.size, Image.Resampling.BOX)
        comparison["compare"](name, reduced)
        for grade in ("4B", "4H"):
            target = np.array(comparison["profile"](scan, grade))
            actual = np.array(comparison["profile"](reduced, grade))
            errors = np.abs(actual - target).mean(axis=0)
            print(name, grade, len(target), "bins, MAE median/SD", errors.round(2))


def sheet(tip, paper, grain, widths, reverse):
    strokes = []
    for i, width in enumerate(widths):
        y = 66 + i * 208
        for path in ([[48, y], [592, y]], [[48, y+130], [592, y+76]]):
            strokes.append(dict(brush="graphite", tip=tip, paper=paper, grade="6b",
                                grain=grain, width=width, pressure=[0.6, 0.6],
                                points=path[::-1] if reverse else path))
    return strokes


def measure(ink, plain):
    # Exclude edges. Only use tiles entirely inside the mark.
    mask = plain > plain.max() * 0.78
    delta = ink - plain
    tiles = np.lib.stride_tricks.sliding_window_view
    centers = tiles(mask, (5, 5)).all(axis=(-2, -1))
    coarse = tiles(delta, (5, 5))[centers].mean(axis=(-2, -1)).std()
    fine = np.abs(np.diff(delta, axis=1))[mask[:, :-1] & mask[:, 1:]].mean()
    return coarse, fine, ink.sum()/plain.sum()


def grid_strength(delta, mask):
    # Measure alignment with the original fibre lattice (2.9 x 5.4 paper units).
    # Its interpolation flattens the gradient near each cell boundary.
    # Remove mean energy before projecting, since the mask is irregular.
    dy, dx = np.indices(delta.shape) + 0.5
    scores = []
    for axis, phase in [(0, (dy+0.5)/5.4), (1, (dx+0.5+0.18*dy)/2.9)]:
        interior = mask & np.roll(mask, -1, axis=axis)
        energy = np.square(np.roll(delta, -1, axis=axis) - delta)[interior]
        harmonic = np.exp(2j*np.pi*phase[interior])
        scores.append(abs(np.mean((energy/energy.mean()-1)*harmonic)))
    return np.mean(scores)


def run(server, cid, tip, papers):
    widths = (16, 28, 44)
    blank = server.call("get_canvas", **cid)

    def render(paper, grain, reverse=False):
        strokes = sheet(tip, paper, grain, widths, reverse)
        server.call("draw_curves", **cid, units="px", strokes=strokes)
        png = server.call("get_canvas", **cid)
        server.call("undo", **cid)
        with Image.open(io.BytesIO(png)) as im:
            return 255.0 - np.asarray(im.convert("L"))

    control = render("medium", 0)
    results = {}
    grids = {}
    reversed_control = render("medium", 0, True)
    for paper, grain in papers:
        if paper == "sketch" and not np.array_equal(render(paper, 0), control):
            raise ValueError("Changed the untextured mark")
        forward = render(paper, grain)
        backward = render(paper, grain, True)
        plain = render(paper, 0) if tip == "flat" and paper == "smooth" else control
        back_plain = render(paper, 0, True) if tip == "flat" and paper == "smooth" else reversed_control
        stats = []
        for i, width in enumerate(widths):
            for j in range(2):
                y = 66 + i*208 + 103*j
                roi = np.s_[y-50:y+50, 80:560]
                stats.append(measure(forward[roi], plain[roi]))
        table = np.array(stats)
        results[paper, grain] = table
        mask = (plain > 0.78*plain.max()) & (back_plain > 0.78*back_plain.max())
        corr = np.corrcoef((forward-plain)[mask], (backward-back_plain)[mask])[0, 1]
        grids[paper, grain] = grid_strength(forward-plain, mask)
        print(tip, paper, grain, "coarse/fine/ink", table.mean(axis=0).round(3),
              "grid", round(grids[paper, grain], 4),
              "reverse correlation", round(corr, 3), flush=True)
    if server.call("get_canvas", **cid) != blank:
        raise ValueError("Undo mismatch")
    if ("sketch", 0.5) in results:
        old, new = results["medium", 0.5], results["sketch", 0.5]
        if not grids["sketch", 0.5] < grids["medium", 0.5]:
            raise ValueError("Expected weaker alignment with the original paper grid")
        print(tip, "coarse new/old by width (horizontal/sloped)", (new[:, 0]/old[:, 0]).round(3))
        if not np.all(np.isfinite(new)) or not np.all(new[:, 0] < old[:, 0]):
            raise ValueError("Expected less coarse variation across all bands")
        if np.any(np.abs(new[:, 2] - 1) > 0.06) or np.any(new[:, 1] < old[:, 1]*0.65):
            raise ValueError("Too much loss of tone or fine detail")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--baseline", action="store_true")
    parser.add_argument("--quick", action="store_true")
    parser.add_argument("--paper", type=Path, help="Verified local Sousa and Buchanan PDF")
    args = parser.parse_args()
    server = Server(args.binary.resolve())
    try:
        server.rpc("initialize", protocolVersion="2025-06-18", capabilities={},
                   clientInfo=dict(name="paper-study", version="1"))
        server.rpc("notifications/initialized")
        with tempfile.TemporaryDirectory() as directory:
            server.call("create_project", project_name="texture", parent_dir=directory)
            if not args.baseline:
                study(args.paper, server)
            comp = server.call("create_composition", name="study", width=640, height=640,
                               background="#FFFFFF")
            cid = dict(composition_id=comp["composition_id"])
            cases = [("medium", 0.5), ("smooth", 0.5), ("medium", 0.25)]
            if not args.baseline:
                cases.append(("sketch", 0.5))
            for tip in (["fine"] if args.baseline or args.quick else ["fine", "point", "side", "flat"]):
                run(server, cid, tip, cases)
    finally:
        server.close()


if __name__ == "__main__":
    main()
