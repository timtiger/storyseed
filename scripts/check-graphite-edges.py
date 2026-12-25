"""Compare directed pencil edges at several resolutions via local stdio MCP."""
import argparse
from pathlib import Path
import runpy
import tempfile

import numpy as np

study = runpy.run_path(str(Path(__file__).with_name("check-graphite-settling.py")))


def edges(server, tmp, width, output):
    scale = width / 960
    rows = (90, 210, 330, 450)
    strokes = []
    for i, feather in enumerate((0, [0, 1], [1, 0], [1, 0])):
        xs = (810, 150) if i == 3 else (150, 810)
        strokes.append(dict(brush="graphite", grade="6b", paper="layered", tip="point",
                            grain=0, width=84*scale, pressure=[1, 1], feather=feather,
                            points=[[x*scale, rows[i]*scale] for x in xs]))
    recipe = dict(composition_id="cmp_001", units="px", strokes=strokes)
    image = study["render"](server, tmp, f"edges-{width}", (width, round(540*scale)),
                            recipe, output if width == 960 else None)
    # The top/bottom pairs use the same pixel phase at every row.
    pixels = np.asarray(image)
    extent = round(54*scale)
    bands = [pixels[round(y*scale)-extent:round(y*scale)+extent] for y in rows]
    straight = slice(round(190*scale), round(770*scale))
    hard, down, up, reverse = bands
    assert np.array_equal(down[:extent, straight], hard[:extent, straight])
    assert np.array_equal(up[extent:, straight], hard[extent:, straight])
    assert np.array_equal(down[::-1, straight], up[:, straight])
    assert np.array_equal(down[:, straight], reverse[:, straight])
    # Measure 50% to 10% of centre darkness on either side of the second line.
    profile = 255 - down[:, straight].mean(axis=1)
    peak = profile.max()
    spans = [np.count_nonzero((p < peak*.5) & (p > peak*.1))/scale
             for p in (profile[:extent], profile[extent:])]
    assert spans[0] <= 1 and spans[1] > 10
    print(width, "upper / lower transition at 540p", np.round(spans, 3), flush=True)
    return spans


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--scales", action="store_true")
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("enable assertions")
    if args.output:
        args.output.mkdir(exist_ok=True, parents=True)
    server = study["study"]["resolution"]["Server"](args.binary.resolve())
    try:
        server.rpc("initialize", protocolVersion="2025-06-18", capabilities={},
                   clientInfo=dict(name="edges", version="1"))
        server.rpc("notifications/initialized")
        with tempfile.TemporaryDirectory() as tmp:
            ref = edges(server, tmp, 960, args.output)
            if args.scales:
                for width in (2560, 3840, 7680):
                    spans = edges(server, tmp, width, None)
                    np.testing.assert_allclose(ref, spans, atol=1.)
    finally:
        server.close()
