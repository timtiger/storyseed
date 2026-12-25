"""Render the same graphite composition through local Free MCP. Requires Pillow."""
import argparse
import base64
import io
import json
from pathlib import Path
import runpy
import tempfile
from time import perf_counter

from PIL import Image, ImageChops, ImageStat

Server = runpy.run_path(str(Path(__file__).with_name("test-figure-mcp.py")))["Server"]
EXAMPLES = Path(__file__).resolve().parents[1] / "docs" / "examples"
SIZES = {"2k": (2560, 1440), "4k": (3840, 2160), "8k": (7680, 4320)}


def recipe(w, h):
    args = json.loads((EXAMPLES / "graphite-orchid-sketch.json").read_text(encoding="utf8"))
    scale = min(w / 1100, h / 900)
    for stroke in args["strokes"]:
        stroke["width"] *= scale
        stroke["points"] = [[w/2 + (x-550)*scale, h/2 + (y-450)*scale]
                            for x, y in stroke["points"]]
    return args


def check(server, directory, options, size):
    w, h = SIZES[size]
    server.call("create_project", project_name=size, parent_dir=directory)
    assert server.call("get_project_info")["license_tier"] == "free"
    dims = dict(width=w, height=h) if options.baseline else dict(resolution=size)
    comp = server.call("create_composition", name="orchid", background="#ffffff", **dims)
    assert (comp["width"], comp["height"]) == (w, h)
    cid = dict(composition_id=comp["composition_id"])
    args = recipe(w, h)
    args.update(cid)
    start = perf_counter()
    report = server.call("draw_curves", **args)
    elapsed = perf_counter() - start
    assert report["stroke_count"] == 126
    if not options.baseline:
        preview = server.call("get_canvas", **cid, max_edge=640)
        if options.output:
            (options.output / f"preview-{size}.png").write_bytes(preview)
        with Image.open(io.BytesIO(preview)) as im:
            assert im.size == (640, 360)
            thumb = im.convert("L")
        server.call("undo", **cid)
        with Image.open(io.BytesIO(server.call("get_canvas", **cid, max_edge=640))) as im:
            assert im.convert("L").getextrema() == (255, 255)
        server.call("redo", **cid)
        assert server.call("get_canvas", **cid, max_edge=640) == preview
    result = server.rpc("tools/call", name="export",
                        arguments=dict(**cid, format="png", supersampling=1))
    assert not result.get("isError"), str(result)[:200]
    png = base64.b64decode(next(c["data"] for c in result["content"] if c["type"] == "image"))
    with Image.open(io.BytesIO(png)) as im:
        assert im.size == (w, h)
        grey = im.convert("L")
        assert grey.getextrema()[0] < 120
        small = grey.resize((640, 360), Image.Resampling.BOX)
        if not options.baseline:
            assert ImageChops.difference(small, thumb).getextrema()[1] <= 1
    if options.output:
        (options.output / f"orchid-{size}.png").write_bytes(png)
    print(size, w, h, len(png), "bytes, draw", round(elapsed, 3), "s, darkness",
          round(255 - ImageStat.Stat(grey).mean[0], 4), flush=True)
    return small


def check_portrait(server, directory):
    server.call("create_project", project_name="portrait", parent_dir=directory)
    server.call("create_composition", name="custom", width=32, height=32)
    page = server.call("create_composition", name="portrait", resolution="8k", portrait=True)
    cid = dict(composition_id=page["composition_id"])
    assert (page["width"], page["height"]) == (4320, 7680)
    server.call("draw_curves", **cid, strokes=[
        dict(brush="graphite", paper="sketch", tip="fine", width=1,
             points=[[10, 80], [50, 45], [90, 20]])])
    result = server.rpc("tools/call", name="get_canvas", arguments=dict(**cid, max_edge=960))
    info = json.loads(result["content"][0]["text"])
    assert (info["width"], info["height"]) == (4320, 7680)
    assert (info["preview_width"], info["preview_height"]) == (540, 960)
    data = next(c["data"] for c in result["content"] if c["type"] == "image")
    with Image.open(io.BytesIO(base64.b64decode(data))) as im:
        assert im.size == (540, 960) and im.getchannel("A").getbbox()
    third = server.rpc("tools/call", name="create_composition",
                       arguments=dict(name="third", resolution="1080p"))
    assert third.get("isError") and "at most 2" in third["content"][0]["text"]
    print("Portrait, preview metadata and Free composition limit OK")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--baseline", action="store_true", help="Explicit dimensions, no preview")
    parser.add_argument("--output", type=Path, help="Keep native PNGs in this directory")
    options = parser.parse_args()
    if not __debug__:
        parser.error("enable assertions")
    if options.output:
        options.output.mkdir(parents=True, exist_ok=True)
    server = Server(options.binary.resolve())
    try:
        server.rpc("initialize", protocolVersion="2025-06-18", capabilities={},
                   clientInfo=dict(name="resolution", version="1"))
        server.rpc("notifications/initialized")
        with tempfile.TemporaryDirectory() as directory:
            if not options.baseline:
                check_portrait(server, directory)
            images = [check(server, directory, options, size) for size in SIZES]
            for image in images[1:]:
                diff = ImageStat.Stat(ImageChops.difference(images[0], image)).mean[0]
                print("640px mean absolute difference from 2k:", round(diff, 4))
                assert diff < 2
    finally:
        server.close()


if __name__ == "__main__":
    main()
