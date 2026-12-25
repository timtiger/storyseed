"""Measure recovered tone, pressure and eraser width via local MCP (NumPy and Pillow)."""
import argparse
import io
import json
from pathlib import Path
import runpy
import tempfile
from time import perf_counter

import numpy as np
from PIL import Image

study = runpy.run_path(str(Path(__file__).with_name("check-graphite-texture.py")))
forces = (0.18, 0.42, 0.70, 1.0)


def swatches(width, separate):
    scale = width / 960
    dims = (width, round(540 * scale))
    strokes, lifts = [], []
    for row, force in enumerate(forces):
        y = (66 + row * 135) * scale
        for col, count in enumerate((1, 2, 4)):
            x = (160 + col * 320) * scale
            strokes.append(dict(brush="graphite", grade="6b", paper="layered", tip="point",
                                width=94*scale, grain=0.26, pressure=[0.92]*2,
                                points=[[x+i*scale, y] for i in (-96, 96)]))
            for offset, diameter in [(-12, 30), (21, 2)]:
                stroke = dict(brush="lift", opacity=1, width=diameter*scale,
                              pressure=[force]*2,
                              points=[[x+i*scale, y+offset*scale] for i in (-90, 90)])
                if separate:
                    lifts.extend([stroke]*count)
                else:
                    lifts.append(dict(stroke, passes=count))
    return dims, strokes, lifts


def sheet(server, tmp, width, output, separate=False):
    scale = width / 960
    dims, strokes, lifts = swatches(width, separate)
    recipe = dict(composition_id="cmp_001", units="px", strokes=strokes)
    cid = study["draw"](server, tmp, f"lift-{width}", dims, recipe)

    def canvas():
        png = server.call("get_canvas", **cid)
        gray = Image.open(io.BytesIO(png)).convert("L")
        return png, np.asarray(gray)

    _, base = canvas()
    start = perf_counter()
    server.call("draw_curves", **cid, units="px", strokes=lifts)
    print(width, "lift seconds", round(perf_counter() - start, 3))
    png, result = canvas()
    if width == 960 and output:
        recipe["strokes"] = strokes + lifts
        stem = "graphite-lift-sheet" if separate else "graphite-lift-passes"
        (output / f"{stem}.json").write_text(json.dumps(recipe, separators=(",", ":"))+"\n")
        (output / f"{stem}.png").write_bytes(png)
    assert (result >= base).all()
    recovered, fine = np.zeros((4, 3)), np.zeros((4, 3))
    for row in range(4):
        y = 66 + row*135
        for col in range(3):
            x = 160 + col*320
            xs = slice(round((x-72)*scale), round((x+72)*scale))
            block = np.s_[round((y-15)*scale):round((y-9)*scale), xs]
            recovered[row, col] = (result[block]-base[block]).mean() / (255-base[block]).mean()
            hair = np.s_[round((y+18)*scale):round((y+24)*scale), xs]
            fine[row, col] = (result[hair]-base[hair]).sum() / (scale * base[hair].shape[1])
    print(width, "wide recovery %", (100*recovered).round(1), "hairline integrated gain", fine.round(1))
    for matrix in (recovered, fine):
        assert (np.diff(matrix, axis=0) > 0).all()
        assert (np.diff(matrix, axis=1) > 0).all()
    return recovered, fine


def paths(server, tmp, width, separate):
    """Measure total lift on a slanted line and a curved, tapered highlight."""
    scale = width / 960
    dims = width, round(540 * scale)
    strokes, lifts = [], []
    for i, path in enumerate(([(23, 12), (161, 58)],
                              [(23, 58), (57, 16), (105, 33), (159, 12)])):
        def coords(points):
            return [[(x + 120.25)*scale, (y + 110.375 + 180*i)*scale] for x, y in points]

        strokes.append(dict(brush="graphite", grade="6b", paper="layered", tip="point",
                            width=96*scale, grain=0, pressure=[0.92]*2,
                            points=coords([(0, 35), (182, 35)])))
        stroke = dict(brush="lift", width=2*scale, pressure=[1, 1] if i == 0 else [0.2, 1, 0.8, 0.05],
                      points=coords(path))
        lifts.extend([stroke]*4 if separate else [dict(stroke, passes=4)])
    cid = study["draw"](server, tmp, f"paths-{width}", dims, dict(units="px", strokes=strokes))

    def darkness():
        image = Image.open(io.BytesIO(server.call("get_canvas", **cid))).convert("L")
        gray = np.asarray(image)
        return np.array([(255-gray[round(y*scale):round((y+100)*scale)]).sum(dtype=float)
                         for y in (100, 280)]) / scale**2

    before = darkness()
    server.call("draw_curves", **cid, units="px", strokes=lifts)
    gains = before - darkness()
    print(width, "slanted / curved gain", gains.round(1), flush=True)
    assert (gains > 0).all()
    return gains


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--scales", action="store_true")
    parser.add_argument("--separate", action="store_true", help="replay individual strokes as in round 18")
    parser.add_argument("--paths", action="store_true", help="test slanted and curved paths instead")
    args = parser.parse_args()
    if not __debug__:
        parser.error("run with assertions enabled")
    if args.output:
        args.output.mkdir(exist_ok=True, parents=True)
    server = study["resolution"]["Server"](args.binary.resolve())
    try:
        server.rpc("initialize", protocolVersion="2025-06-18", capabilities={},
                   clientInfo=dict(name="lift", version="1"))
        server.rpc("notifications/initialized")
        with tempfile.TemporaryDirectory() as tmp:
            widths = (2560, 3840, 7680) if args.scales else ()
            if args.paths:
                reference = paths(server, tmp, 960, args.separate)
                for width in widths:
                    gains = paths(server, tmp, width, args.separate)
                    if not args.separate:
                        np.testing.assert_allclose(gains, reference, rtol=0.025)
            else:
                wide, fine = sheet(server, tmp, 960, args.output, args.separate)
                for width in widths:
                    other, lines = sheet(server, tmp, width, None, args.separate)
                    np.testing.assert_allclose(wide, other, atol=0.002)
                    if not args.separate:
                        np.testing.assert_allclose(fine, lines, rtol=0.025, atol=0.5)
    finally:
        server.close()
