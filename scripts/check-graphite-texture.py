"""Compare paper at native and reduced scales. Requires Pillow, NumPy and PyMuPDF."""
import argparse
import io
import json
from pathlib import Path
import runpy
import tempfile
from time import perf_counter

import numpy as np
from PIL import Image

folder = Path(__file__).parent
cmp = runpy.run_path(str(folder / "compare-graphite.py"))
resolution = runpy.run_path(str(folder / "check-graphite-resolution.py"))


def stats(image):
    gray = np.asarray(image.convert("L"), dtype=float)
    values = []
    for x, y in cmp["CENTERS"].values():
        patch = gray[y-12:y+12, x-12:x+12]
        values.append([np.median(patch), patch.std(),
                       np.abs(np.diff(patch, axis=1)).mean(),
                       np.abs(np.diff(patch, axis=0)).mean()])
    return np.array(values)


def compare(scan, im, label):
    reduced = im.convert("L").resize(scan.size, Image.Resampling.BOX)
    print(label, "4B / 4H / overlap (median, SD, horizontal and vertical differences)")
    print(stats(reduced).round(2))
    rows = []
    for grade in ("4B", "4H"):
        ref = np.array(cmp["profile"](scan, grade))
        actual = np.array(cmp["profile"](reduced, grade))
        rows.append(np.abs(actual-ref).mean(axis=0))
    print("MAE (median, SD)", np.round(rows, 2).tolist(), flush=True)
    return np.array(rows)


def draw(server, directory, name, dims, recipe):
    server.call("create_project", project_name=name, parent_dir=directory)
    comp = server.call("create_composition", name=name, width=dims[0], height=dims[1],
                       background="#ffffff")
    cid = dict(composition_id=comp["composition_id"])
    start = perf_counter()
    report = server.call("draw_curves", **dict(recipe, **cid))
    elapsed = perf_counter() - start
    print(name, report["stroke_count"], "strokes", round(elapsed, 3), "s")
    return cid


def sample(server, directory, scan, output):
    strokes, sketch = cmp["study"]("sketch-flat")
    recipe = dict(composition_id="cmp_001", units="px", strokes=strokes)
    control = draw(server, directory, "sketch", sketch.size, recipe)
    original = Image.open(io.BytesIO(server.call("get_canvas", **control)))
    assert original.convert("L").tobytes() == sketch.tobytes()
    recipe["strokes"] = [dict(s, paper="textured") for s in strokes]
    cid = draw(server, directory, "cross", sketch.size, recipe)
    png = server.call("get_canvas", **cid)
    im = Image.open(io.BytesIO(png))
    assert im.size == sketch.size
    if output:
        (output / "graphite-textured-flat.png").write_bytes(png)
        (output / "graphite-textured-flat.json").write_text(json.dumps(recipe, indent=2)+"\n")
    print("Reference", stats(scan).round(2))
    baseline = compare(scan, sketch, "sketch")
    actual = compare(scan, im, "textured")
    if not np.all(actual[:, 1] < baseline[:, 1]):
        raise ValueError("Lost reference contrast")
    if np.any(actual[:, 0] > baseline[:, 0] + 3):
        raise ValueError("Tone drifted too far from the sketch control")


def hairlines(server, directory):
    fine = runpy.run_path(str(folder / "check-graphite-fine.py"))
    totals = np.zeros(2, dtype=int)
    for size in (320, 640, 960):
        server.call("create_project", project_name=f"fine-{size}", parent_dir=directory)
        comp = server.call("create_composition", name="fine", width=size, height=size,
                           background="#FFFFFF")
        cid = dict(composition_id=comp["composition_id"])
        for angle in ("horizontal", "vertical", "slanted"):
            control, current = [fine["compare"](server, cid, paper, angle)
                                for paper in ("sketch", "textured")]
            assert control[0] == current[0] and current[2] <= control[2]
            totals += (current[0], current[2])
    print("Fine samples and gaps", *totals)


def scales(server, directory, output):
    for paper in ("sketch", "textured"):
        previews = []
        for size, dims in resolution["SIZES"].items():
            args = resolution["recipe"](*dims)
            for s in args["strokes"]:
                s["paper"] = paper
            name = f"{paper}-{size}"
            cid = draw(server, directory, name, dims, args)
            png = server.call("get_canvas", **cid, max_edge=640)
            im = Image.open(io.BytesIO(png))
            assert im.size == (640, 360)
            previews.append(255. - np.asarray(im.convert("L")))
            if output:
                (output / f"{name}.png").write_bytes(png)
            server.call("undo", **cid)
            server.call("redo", **cid)
            assert server.call("get_canvas", **cid, max_edge=640) == png
        # Ignore the white margins. Use the union to include missing marks.
        mask = np.maximum.reduce(previews) > 10
        for other in previews[1:]:
            error = np.abs(previews[0]-other)[mask]
            print(paper, "ink MAE, p95", np.round([error.mean(), np.percentile(error, 95)], 3))
            assert error.mean() < 3


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--paper", type=Path, required=True)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--scales", action="store_true")
    parser.add_argument("--hairlines", action="store_true")
    opts = parser.parse_args()
    if not __debug__:
        parser.error("enable assertions")
    if opts.output:
        opts.output.mkdir(exist_ok=True, parents=True)
    scan = cmp["reference"](opts.paper)
    server = resolution["Server"](opts.binary.resolve())
    try:
        server.rpc("initialize", protocolVersion="2025-06-18", capabilities={},
                   clientInfo=dict(name="paper", version="1"))
        server.rpc("notifications/initialized")
        with tempfile.TemporaryDirectory() as d:
            sample(server, d, scan, opts.output)
            if opts.scales:
                scales(server, d, opts.output)
            if opts.hairlines:
                hairlines(server, d)
    finally:
        server.close()


if __name__ == "__main__":
    main()
