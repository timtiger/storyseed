"""Measure how adding waypoints changes a graphite stroke on a fixed page."""
import argparse
import io
import math
from pathlib import Path
import runpy
from statistics import mean
import tempfile

from PIL import Image

Server = runpy.run_path(str(Path(__file__).with_name("test-figure-mcp.py")))["Server"]


def line(n, y, shape):
    def height(t):
        if shape == "straight":
            return y
        return y - 34 * math.sin(math.pi*t) + 10 * math.sin(2*math.pi*t)

    return [[80 + 640*i/(n-1), round(height(i/(n-1)), 4)] for i in range(n)]


def profile(image, y):
    pixels = image.load()
    centers, loads = [], []
    for x in range(90, 710):
        weights = [255 - pixels[x, j] for j in range(y-65, y+30)]
        load = sum(weights)
        if load == 0:
            raise ValueError(f"Blank cross-section at {x}, row {y}")
        centers.append(sum(i*w for i, w in enumerate(weights))/load)
        loads.append(load)
    return centers, loads


def rms(values):
    return math.sqrt(mean(v*v for v in values))


def compare(server, cid, shape, baseline_only):
    rows = [90, 200, 310, 420, 530]
    counts = [5, 9, 17, 33, 65]

    def paint(mode=None, seed=None):
        strokes = [dict(brush="graphite", grade="4b", tip="fine", curve="natural",
                        width=6, grain=0, points=line(n, y, shape))
                   for n, y in zip(counts, rows)]
        if mode:
            for s in strokes:
                s.update({mode: 0.9, "seed": seed})
        server.call("draw_curves", **cid, units="px", strokes=strokes)
        png = server.call("get_canvas", **cid)
        server.call("undo", **cid)
        with Image.open(io.BytesIO(png)) as img:
            gray = img.convert("L")
        return [profile(gray, y) for y in rows]

    control = paint()
    for mode in (["hand"] if baseline_only else ["hand", "flow"]):
        differences = []
        for seed in (17, 23, 41):
            result = paint(mode, seed)
            # Subtract each density's own unperturbed curve to isolate the motion.
            residuals = [[a-b for a, b in zip(curve, ref)]
                         for (curve, _), (ref, _) in zip(result, control)]
            offsets = [rms([a-b for a, b in zip(row, residuals[-1])]) for row in residuals[:-1]]
            differences.append(offsets)
            # Total darkness per column is a proxy for line weight, not a
            # direct measurement of the pressure exerted by a pencil.
            gains = [[a/b for a, b in zip(ink, ref)]
                     for (_, ink), (_, ref) in zip(result, control)]
            change = rms([a-b for a, b in zip(gains[0], gains[-1])])
            print(shape, mode, seed, "RMS shift", [round(rms(row), 3) for row in residuals],
                  "vs 65", [round(x, 3) for x in offsets],
                  "5 vs 65 darkness ratio RMS", round(change, 4), flush=True)
            if mode == "flow" and (max(offsets) > 0.1 or min(map(rms, residuals)) < 1):
                raise ValueError("Expected stable, non-zero motion across sampling densities")
        print("mean", shape, mode, [round(mean(col), 3) for col in zip(*differences)])


def grass(server):
    """Replay five previously spaced lines without altering the waypoints."""
    study = runpy.run_path(str(Path(__file__).with_name("check-graphite-gesture.py")))
    strokes = study["recipe"]("gesture-fine")
    with Image.open(study["examples"] / "graphite-gesture-fine.png") as original:
        width, height = original.size
        baseline = original.convert("L").tobytes()
    with tempfile.TemporaryDirectory() as folder:
        server.call("create_project", project_name="blades", parent_dir=folder)
        comp = server.call("create_composition", name="grass", width=width, height=height,
                           background="#FFFFFF")
        cid = dict(composition_id=comp["composition_id"])
        for amount in (0, 0.25, 0.55, 0.9):
            marks = [dict(s, flow=amount) for s in strokes]
            result = server.call("draw_curves", **cid, strokes=marks, check={"separate": True})
            png = server.call("get_canvas", **cid)
            server.call("undo", **cid)
            with Image.open(io.BytesIO(png)) as img:
                gray = img.convert("L")
            if not amount and gray.tobytes() != baseline:
                raise ValueError("flow=0 changed the original study")
            rows = sum(study["bands"](gray, y) == 5 for y in range(349, 432))
            issues = [issue["code"] for issue in result["check"]["issues"]]
            print("grass", amount, rows, "/ 83", issues)
            if amount == 0.9 and "crowded" not in issues:
                raise ValueError("The checker missed the high-flow crowding case")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    scope = parser.add_mutually_exclusive_group()
    scope.add_argument("--baseline-only", action="store_true")
    scope.add_argument("--grass-only", action="store_true")
    args = parser.parse_args()
    server = Server(args.binary.resolve())
    try:
        server.rpc("initialize", protocolVersion="2025-06-18", capabilities={},
                   clientInfo=dict(name="flow-study", version="1"))
        server.rpc("notifications/initialized")
        if not args.baseline_only:
            grass(server)
        if args.grass_only:
            return
        with tempfile.TemporaryDirectory() as folder:
            server.call("create_project", project_name="flow", parent_dir=folder)
            comp = server.call("create_composition", name="test", width=800, height=600,
                               background="#FFFFFF")
            cid = dict(composition_id=comp["composition_id"])
            for shape in ("straight", "arc"):
                compare(server, cid, shape, args.baseline_only)
    finally:
        server.close()


if __name__ == "__main__":
    main()
