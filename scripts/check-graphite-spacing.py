"""Verify contour spacing on the rendered page with a local StorySeed binary."""
import argparse
from pathlib import Path
import runpy
import tempfile

import numpy as np

study = runpy.run_path(str(Path(__file__).with_name("check-graphite-settling.py")))


def check(server, directory, width, out):
    scale = width / 960
    strokes = []
    for i, bias in enumerate((-0.9, 0, 0.9)):
        x = 55 + 305 * i
        def guide(points):
            return [[(x + dx) * scale, y * scale] for dx, y in points]
        strokes.append(dict(brush="graphite", grade="6b", tip="fine", grain=0,
                            width=3 * scale, pressure=[0, 1, 1, 1, 0],
                            points=guide([(0, 200), (48, 126), (115, 90), (162, 96), (235, 145)]),
                            repeat=dict(count=14, bias=bias,
                                        to=guide([(28, 329), (60, 398), (115, 450),
                                                  (186, 433), (235, 385)]))))
    args = dict(units="px", composition_id="cmp_001", strokes=strokes)
    image = study["render"](server, directory, f"spacing-{width}", (width, round(540*scale)),
                            args, out if width == 960 else None)
    # At the shared middle x the guides have horizontal tangents.
    errors = []
    for i, stroke in enumerate(strokes):
        x = round((170 + 305*i) * scale)
        column = 255 - np.asarray(image)[:, x]
        ink = np.flatnonzero(column > 30)
        groups = np.split(ink, np.where(np.diff(ink) > 1)[0]+1)
        assert len(groups) == 14, (width, i, len(groups))
        centers = np.array([np.average(g + .5, weights=column[g]) for g in groups])/scale
        t = np.linspace(0, 1, 14)
        expected = 90 + 360*(t + .9*stroke["repeat"]["bias"]*t*(1-t))
        errors.append(abs(centers-expected).max())
    print(width, "max error at 540p", np.round(errors, 3), flush=True)
    assert max(errors) < .6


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
    server = study["study"]["resolution"]["Server"](args.binary.resolve())
    try:
        server.rpc("initialize", protocolVersion="2025-06-18", capabilities={},
                   clientInfo=dict(name="spacing", version="1"))
        server.rpc("notifications/initialized")
        with tempfile.TemporaryDirectory() as directory:
            for width in ((960, 2560, 3840, 7680) if args.scales else (960,)):
                check(server, directory, width, args.output)
    finally:
        server.close()

