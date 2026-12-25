"""Measure repeated contacts, tonal drift and pressure with local stdio MCP."""
import argparse
import io
import json
from pathlib import Path
import runpy
import tempfile

import numpy as np
from PIL import Image

study = runpy.run_path(str(Path(__file__).with_name("check-graphite-texture.py")))
examples = study["cmp"]["EXAMPLES"]


def recipe(paper, retrace, grade, grain=0.62):
    strokes = []
    for row, force in enumerate((0.12, 0.36, 0.65, 0.92)):
        for col, n in enumerate((1, 2, 4, 8)):
            x, y = 44 + col*240, 80 + row*160
            points = [[x, y], [x+152, y]]
            if retrace:
                points = [points[i % 2] for i in range(n+1)]
            stroke = dict(brush="graphite", paper=paper, grade=grade, tip="flat", width=94,
                          grain=grain, points=points, pressure=[force]*len(points))
            if len(points) > 2:
                stroke["corners"] = list(range(2, len(points)))
            strokes.extend([stroke] * (1 if retrace else n))
    return dict(units="px", composition_id="cmp_001", strokes=strokes)


def render(server, directory, name, dims, args, output=None, edge=None):
    cid = study["draw"](server, directory, name, dims, args)
    png = server.call("get_canvas", **cid, **({"max_edge": edge} if edge else {}))
    if output:
        (output / f"graphite-{name}.png").write_bytes(png)
        (output / f"graphite-{name}.json").write_text(json.dumps(args, separators=(",", ":"))+"\n")
    return Image.open(io.BytesIO(png)).convert("L")


def bands(im):
    page = np.asarray(im, dtype=float)
    patches = page.reshape(4, 160, 4, 240)[:, 66:94, :, 68:172]
    return patches.mean(axis=(1, 3)), patches.std(axis=(1, 3))


def series(server, directory, args):
    for retrace in (False, True):
        for grade in ("4b", "2b", "6b") if args.full else ("4b",):
            results = []
            for paper in ("textured",) if args.baseline else ("textured", "layered"):
                name = f"{paper}-{'returns' if retrace else 'coats'}-{grade}"
                im = render(server, directory, name, (960, 640), recipe(paper, retrace, grade),
                            args.output if grade == "4b" else None)
                gray, sd = bands(im)
                print("Mean gray", gray.round(1), "SD", sd.round(1), sep="\n", flush=True)
                results.append((gray, sd))
            if not args.baseline:
                (old, before), (new, after) = results
                assert abs(new[0, 0]-old[0, 0]) < 1 and abs(before[0, 0]-after[0, 0]) < 1
                assert np.all(np.diff(new, axis=1) <= 0)
                assert np.all(np.diff(new, axis=0) <= 0)
                assert np.all(after[2:, 1:] < before[2:, 1:])


def check(server, directory, args):
    for name, dims in (("ridge", (1140, 700)), ("textured-flat", (723, 741))):
        path = examples / f"graphite-{name}.json"
        doc = json.loads(path.read_text(encoding="utf8"))
        assert all(s["paper"] == "textured" for s in doc["strokes"])
        for s in doc["strokes"]:
            s["paper"] = "layered"
        with Image.open(path.with_suffix(".png")) as im:
            original = im.convert("L")
        revised = render(server, directory, "layered-"+name.removeprefix("textured-"),
                         dims, doc, args.output)
        if name == "ridge":
            for version in (original, revised):
                patch = np.asarray(version, dtype=float)[180:365, 589:656]
                print("East face mean, SD, adjacent difference", np.round(
                    [patch.mean(), patch.std(), np.abs(np.diff(patch, axis=1)).mean()], 2))
        elif args.paper:
            scan = study["cmp"]["reference"](args.paper)
            print("scan", study["stats"](scan).round(2))
            study["compare"](scan, original, "textured")
            study["compare"](scan, revised, "layered")


def scales(server, directory):
    runner = study["resolution"]
    for paper in ("textured", "layered"):
        previews = []
        for size, dims in runner["SIZES"].items():
            recipe = runner["recipe"](*dims)
            for stroke in recipe["strokes"]:
                stroke["paper"] = paper
            im = render(server, directory, f"{paper}-{size}", dims, recipe, edge=640)
            assert im.size == (640, 360)
            previews.append(255. - np.asarray(im, dtype=float))
        mask = np.maximum.reduce(previews) > 10
        for other in previews[1:]:
            delta = np.abs(other - previews[0])[mask]
            print(paper, "preview error (mean/p95)", round(delta.mean(), 3), np.percentile(delta, 95))
            assert delta.mean() < 3


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--paper", type=Path)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--baseline", action="store_true")
    parser.add_argument("--full", action="store_true")
    parser.add_argument("--scales", action="store_true", help="Measure 2K/4K/8K orchid and exit")
    args = parser.parse_args()
    if not __debug__:
        parser.error("enable assertions")
    if args.output:
        args.output.mkdir(exist_ok=True, parents=True)
    server = study["resolution"]["Server"](args.binary.resolve())
    try:
        server.rpc("initialize", protocolVersion="2025-06-18", capabilities={},
                   clientInfo=dict(name="settling", version="1"))
        server.rpc("notifications/initialized")
        with tempfile.TemporaryDirectory() as d:
            if args.scales:
                scales(server, d)
                return
            series(server, d, args)
            if not args.baseline:
                check(server, d, args)
    finally:
        server.close()


if __name__ == "__main__":
    main()
