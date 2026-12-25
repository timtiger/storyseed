"""Exercise directional graphite transport with the local release MCP. Requires Pillow and NumPy."""
import argparse
import json
from pathlib import Path
import runpy
import tempfile

import numpy as np
from PIL import Image

study = runpy.run_path(str(Path(__file__).with_name("check-graphite-settling.py")))


def sheet(scale):
    strokes = []
    for row, force in enumerate((0., 0.35, 0.7, 1.)):
        y = row * 135 + 67
        for col in range(3):
            x = col * 320 + 160
            strokes.append(dict(brush="graphite", tip="point", grade="6b", paper="layered",
                                width=34*scale, pressure=[0.8]*2, grain=0.32,
                                points=[[x*scale, (y+i)*scale] for i in (-39, 39)]))
            if force:
                delta = (113, -113, 113)[col]
                stroke = dict(brush="stump", width=96*scale, opacity=1,
                              pressure=[force]*2,
                              points=[[(x+i)*scale, y*scale] for i in (-delta, delta)])
                strokes.extend([stroke] * (3 if col == 2 else 1))
    return dict(composition_id="cmp_001", units="px", strokes=strokes)


def displacement(im, scale):
    gray = 255. - np.asarray(im, dtype=float)
    # QHD has a fractional cell width. Keep the full sheet in pixel space.
    cols = gray.reshape(4, round(135*scale), -1).sum(axis=1)
    positions = (np.arange(gray.shape[1])+0.5)/scale
    edges = np.rint(np.arange(4)*320*scale).astype(int)
    masses, moments = [], []
    for left, right in zip(edges, edges[1:]):
        band = cols[:, left:right]
        masses.append(band.sum(axis=1))
        moments.append(band @ positions[left:right])
    mass = np.stack(masses, axis=1)
    return mass, np.stack(moments, axis=1) / mass


def compare(server, tmp, scale, output):
    dims = (round(960*scale), round(540*scale))
    name = f"stump-sheet-{dims[0]}"
    recipe = sheet(scale)
    new = study["render"](server, tmp, name, dims, recipe, output if scale == 1 else None)
    recipe["strokes"] = [a for a in recipe["strokes"] if a["brush"] == "graphite"]
    base = study["render"](server, tmp, name+"-base", dims, recipe)
    old_mass, old_x = displacement(base, scale)
    mass, x = displacement(new, scale)
    delta = x - old_x
    print("Shift in 960-wide coordinates", delta.round(3))
    print("Max relative change in integrated darkness", np.max(abs(mass/old_mass-1)))
    assert np.allclose(delta[0], 0)
    assert np.all(np.diff(delta * [1, -1, 1], axis=0) > 0)
    assert np.all(delta[1:, 2] > delta[1:, 0])
    assert np.max(abs(mass/old_mass-1)) < 0.005
    return delta


def raven():
    examples = study["examples"]
    control, result = [examples / ("graphite-stump-"+s) for s in ("control", "raven")]
    before, after = [json.loads(p.with_suffix(".json").read_text())["strokes"]
                     for p in (control, result)]
    assert before == [s for s in after if s["brush"] != "stump"]
    for p in [examples / "graphite-layered-raven", control, result]:
        with Image.open(p.with_suffix(".png")) as im:
            gray = np.asarray(im.convert("L"), dtype=float)
        throat = gray[312:386, 452:587]
        neck = gray[430:560, 540:730]
        print(p.name, "throat <=38 (%) / mean / SD / neck adjacent difference", np.round([
            (throat <= 38).mean()*100, throat.mean(), throat.std(),
            np.abs(np.diff(neck, axis=1)).mean()], 3))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--scales", action="store_true")
    args = parser.parse_args()
    if not __debug__:
        parser.error("enable assertions")
    if args.output:
        args.output.mkdir(exist_ok=True, parents=True)
    raven()
    server = study["study"]["resolution"]["Server"](args.binary.resolve())
    try:
        server.rpc("initialize", protocolVersion="2025-06-18", capabilities={},
                   clientInfo=dict(name="stump", version="1"))
        server.rpc("notifications/initialized")
        with tempfile.TemporaryDirectory() as tmp:
            base = compare(server, tmp, 1, args.output)
            if args.scales:
                for factor in (2560/960, 4, 8):
                    scaled = compare(server, tmp, factor, None)
                    error = np.max(abs(scaled-base))
                    print("Max shift discrepancy", error)
                    assert error < 0.1, "check rounding of subpixel travel"
    finally:
        server.close()
