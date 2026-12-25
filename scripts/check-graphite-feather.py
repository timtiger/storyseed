"""Offline swatch check via local MCP. --answer accepts raw JSON, never calls a model."""
import argparse
import io
import json
from pathlib import Path
import runpy
import tempfile
from time import perf_counter

import numpy as np
from PIL import Image

folder = Path(__file__).resolve().parent
Server = runpy.run_path(str(folder / "test-figure-mcp.py"))["Server"]
control = folder.parent / "docs/examples/graphite-feather-control.json"


def validate(strokes):
    assert len(strokes) == 4
    top, mid, low, highlight = strokes
    for s in strokes:
        assert len(s["points"]) >= 2 and all(0 <= v <= 100 for p in s["points"] for v in p)
        assert len({y for x, y in s["points"]}) == 1
    ys = [s["points"][0][1] for s in strokes[:3]]
    width = top["width"]
    assert 12 <= width <= 16 and ys[1]-ys[0] >= width
    assert abs(ys[1]*2-ys[0]-ys[2]) < 0.1 and abs(ys[1]-50) <= 3
    for s in strokes[:3]:
        assert s["brush"] == "graphite" and s["paper"] == "layered"
        assert s["grade"] == "6b" and s["grain"] == 0.12 and s["width"] == width
        assert set(s) <= {"points","brush","paper","grade","grain","width","feather"}
        assert sorted(x for x,y in s["points"]) == sorted(x for x,y in top["points"])
    assert top["feather"] == 0 and 0.4 <= mid["feather"] <= 0.6 and low["feather"] == 1
    xs = [x for x,y in low["points"]]
    assert 65 <= max(xs)-min(xs) <= 75 and abs(min(xs)+max(xs)-100) <= 2
    assert set(highlight) <= {"brush","passes","width","points"}
    assert highlight["brush"] == "lift" and highlight["passes"] == 4
    assert 0 < highlight["width"] <= width/4
    hx = [x for x,y in highlight["points"]]
    assert min(xs) < min(hx) < max(hx) < max(xs) and max(hx)-min(hx) <= 35
    assert abs(highlight["points"][0][1]-ys[2]) <= 1
    return ys


def check(server, tmp, strokes, width, output):
    ys = validate(strokes)
    h = width*9//16
    server.call("create_project", project_name=f"edges-{width}", parent_dir=tmp)
    page = server.call("create_composition", name="edges", width=width, height=h, background="#FFFFFF")
    cid = dict(composition_id=page["composition_id"])
    start = perf_counter()
    server.call("draw_curves", **cid, strokes=strokes[:3])
    elapsed = perf_counter()-start
    def gray(png):
        return np.asarray(Image.open(io.BytesIO(png)).convert("L"))

    before = gray(server.call("get_canvas", **cid))
    profile = 255-before[:,width//3:2*width//3].mean(axis=1)
    edges, centres, spans, jumps = [], [], [], []
    for y in ys:
        row = round(h*y/100)
        end = row + round(h*strokes[0]["width"]/200)
        band = profile[row:end]
        peak = band[:max(1,len(band)//20)].mean()
        centres.append(peak)
        spans.append(np.count_nonzero((band>0.1*peak) & (band<0.9*peak))*540/h)
        edges.append(np.count_nonzero((band>0.1*peak) & (band<0.5*peak))*540/h)
        # Compare the steepest drop over one 540p pixel at every resolution.
        next_row = np.arange(len(band)) + h/540
        shifted = np.interp(next_row, np.arange(len(band)), band)
        jumps.append(np.max(band-shifted))
    print(width, "90-10% width", np.round(spans,2), "max drop", np.round(jumps,2))
    assert min(centres) > 80 and np.ptp(centres) < 5, centres
    assert edges[0] < edges[1] < edges[2], edges
    assert jumps[0] > jumps[1] > jumps[2], jumps
    server.call("draw_curves", **cid, strokes=strokes[3:])
    png = server.call("get_canvas", **cid)
    after = gray(png)
    split = round((ys[1]+ys[2])*h/200)
    assert np.array_equal(before[:split], after[:split])
    assert np.all(after >= before) and np.max(after-before) > 30
    if width == 960 and output:
        output.write_bytes(png)
    print(width, "draw seconds", round(elapsed,3), "centre darkness", np.round(centres,2),
          "50-10% width at 540p", np.round(edges,2), flush=True)
    return edges


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--answer", type=Path, help="strict JSON object with strokes only")
    parser.add_argument("--output", type=Path, help="save a 960x540 PNG")
    parser.add_argument("--scales", action="store_true")
    args = parser.parse_args()
    if not __debug__:
        parser.error("enable assertions")
    data = json.loads((args.answer or control).read_text(encoding="utf-8-sig"))
    if args.answer:
        assert set(data) == {"strokes"}
    print("local control" if not args.answer else "provided answer")
    server = Server(args.binary.resolve())
    try:
        server.rpc("initialize", protocolVersion="2025-06-18", capabilities={},
                   clientInfo=dict(name="feather", version="1"))
        server.rpc("notifications/initialized")
        with tempfile.TemporaryDirectory() as tmp:
            reference = check(server, tmp, data["strokes"], 960, args.output)
            if args.scales:
                for width in (2560, 3840, 7680):
                    edges = check(server, tmp, data["strokes"], width, None)
                    np.testing.assert_allclose(edges, reference, atol=1.5)
    finally:
        server.close()
