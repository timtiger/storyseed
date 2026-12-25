"""Measure loss of graphite contrast along thin strokes using a local MCP binary."""
import argparse
from collections import Counter
import io
from itertools import product
import json
from pathlib import Path
import runpy
from statistics import mean
import tempfile

from PIL import Image


Server = runpy.run_path(str(Path(__file__).with_name("test-figure-mcp.py")))["Server"]


def verify_recipes():
    examples = Path(__file__).resolve().parents[1] / "docs" / "examples"
    bands = runpy.run_path(str(Path(__file__).with_name("check-graphite-cursor.py")))["bands"]

    def read(name):
        return json.loads((examples / f"graphite-{name}.json").read_text(encoding="utf8"))

    for first, second in [("dandelion-point", "dandelion"), ("gesture", "gesture-fine")]:
        original = read(first)
        if not all(s["brush"] == "graphite" and s["tip"] == "point" for s in original["strokes"]):
            raise ValueError("Unexpected control tip")
        expected = [dict(s, tip="fine") for s in original["strokes"]]
        if dict(original, strokes=expected) != read(second):
            raise ValueError(f"{first} recipes differ in more than tip")
        print(first, len(expected), "inputs,", sum(s.get("repeat", {}).get("count", 1) for s in expected), "marks")
        for name in (first, second):
            with Image.open(examples / f"graphite-{name}.png") as image:
                gray = image.convert("L")
                print(name, "darkness", sum(255-pixel for pixel in gray.tobytes()))
                if first == "gesture":
                    print("bands", Counter(bands(gray, row) for row in range(349, 432)))


def texture(control, old, mild, fine, strokes):
    # A horizontal line has no changes in nominal width or pressure.
    # Compare one-pixel and ten-pixel changes in its cross-section peaks.
    baseline = list(profiles(control, strokes, "horizontal"))
    for name, image in (("point", old), ("point grain=0.30", mild), ("fine", fine)):
        values = list(profiles(image, strokes, "horizontal"))
        gaps = sum(c >= 16 and v < 11 for c, v in zip(baseline, values, strict=True))
        variation = []
        for lag in (1, 10):
            diffs = [abs(v-values[i-lag]) for i, v in enumerate(values)
                     if i % 500 >= lag and baseline[i] >= 16]
            variation.append(round(mean(diffs), 2))
        print(name, "gaps", gaps, "mean absolute change at 1 and 10 px", variation)


def marks(orientation):
    settings = product(["hb", "2b", "4b"], [0.15, 0.25, 0.4], [0.09, 0.25, 0.65])
    for i, (grade, width, pressure) in enumerate(settings):
        if orientation == "slanted":
            y = 8 + i * 2.3
            points = [[10, y], [90, y + 24]]
        else:
            y = 10 + i * 3
            points = [[10, y], [90, y]]
            if orientation == "vertical":
                points = [[b, a] for a, b in points]
        yield dict(brush="graphite", points=points, grade=grade, width=width,
                   pressure=[pressure, pressure])


def profiles(image, strokes, orientation):
    # Scan across the stroke. Sample the darkest pixel in a narrow strip
    # without touching neighbouring marks. Omit both end caps.
    if orientation == "vertical":
        image = image.transpose(Image.Transpose.TRANSPOSE)
    size = image.width
    radius = round(size * 0.005)
    pixels = image.load()
    for stroke in strokes:
        start, end = stroke["points"]
        if orientation == "vertical":
            start, end = start[::-1], end[::-1]
        slope = (end[1]-start[1]) / (end[0]-start[0])
        for x in range(round(size*70/640), round(size*570/640)):
            y = round(start[1]*size/100 + slope * (x+0.5-size*start[0]/100))
            yield 255-min(pixels[x, j] for j in range(y-radius, y+radius+1))


def compare(server, cid, paper, orientation):
    strokes = list(marks(orientation))

    def render(tip, grain):
        args = [dict(s, tip=tip, grain=grain, paper=paper) for s in strokes]
        server.call("draw_curves", **cid, strokes=args)
        png = server.call("get_canvas", **cid)
        server.call("undo", **cid)
        with Image.open(io.BytesIO(png)) as image:
            return image.convert("L")

    control = render("point", 0)
    if control.tobytes() != render("fine", 0).tobytes():
        raise ValueError("Fine tip changed the path or pressure with grain disabled")
    old, new = render("point", 0.75), render("fine", 0.75)
    if control.width == 640 and paper == "medium" and orientation == "horizontal":
        texture(control, old, render("point", 0.30), new, strokes)
    rows = list(zip(*(profiles(im, strokes, orientation) for im in (control, old, new)), strict=True))
    usable = [(a, b) for c, a, b in rows if c >= 16]
    gaps = [sum(pair[k] < 11 for pair in usable) for k in (0, 1)]
    ink = [sum(255 - pixel for pixel in im.tobytes()) for im in (old, new)]
    print(control.width, paper, orientation, len(usable), *gaps, f"{ink[1]/ink[0]:.3f}", flush=True)
    return len(usable), *gaps, *ink


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--quick", action="store_true", help="Only run the 640px horizontal medium-paper comparison")
    args = parser.parse_args()
    verify_recipes()
    server = Server(args.binary.resolve())
    results = []
    try:
        server.rpc("initialize", protocolVersion="2025-06-18", capabilities={},
                   clientInfo=dict(name="fine-study", version="1"))
        server.rpc("notifications/initialized")
        print("size paper orientation sampled point_gaps fine_gaps darkness_ratio")
        for size in ((640,) if args.quick else (640, 320, 960)):
            with tempfile.TemporaryDirectory() as directory:
                server.call("create_project", project_name="fine", parent_dir=directory)
                page = server.call("create_composition", name="paper", width=size, height=size,
                                   background="#FFFFFF")
                cid = dict(composition_id=page["composition_id"])
                blank = server.call("get_canvas", **cid)
                for paper, angle in product(("medium", "smooth"), ("horizontal", "vertical", "slanted")):
                    results.append(compare(server, cid, paper, angle))
                    if args.quick:
                        break
                if server.call("get_canvas", **cid) != blank:
                    raise ValueError("Undo failed to restore blank paper")
    finally:
        server.close()
    sampled, old, new, dark_old, dark_new = map(sum, zip(*results))
    print("total", sampled, old, new, f"{dark_new/dark_old:.3f}")
    if any(after >= before or not 0.9 < revised/control < 1.1
           for _, before, after, control, revised in results):
        raise ValueError("Expected fewer near-white samples at comparable total darkness")


if __name__ == "__main__":
    main()
