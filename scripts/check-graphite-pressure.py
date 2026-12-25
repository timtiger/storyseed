"""Sweep 8H pressure on the same paper coordinates before a fixed 3B pass."""
import argparse
import io
import json
from pathlib import Path
import runpy
from statistics import mean
import tempfile

from PIL import Image

suite = runpy.run_path(str(Path(__file__).with_name("test-graphite-mcp.py")))
source = suite["EXAMPLES"] / "graphite-cross-imprint.json"


def sweep(server, directory):
    recipe = json.loads(source.read_text(encoding="utf8"))
    hard, soft = recipe["strokes"]
    server.call("create_project", project_name="pressure", parent_dir=directory)
    page = server.call("create_composition", name="test", width=640, height=640, background="#FFFFFF")
    cid = dict(composition_id=page["composition_id"])

    def center():
        png = server.call("get_canvas", **cid)
        with Image.open(io.BytesIO(png)) as im:
            return im.convert("L").crop((300, 300, 340, 340)).tobytes()

    blank = center()
    server.call("draw_curves", **cid, strokes=[soft])
    control = center()
    server.call("undo", **cid)
    previous = None
    print("pressure  8H_mean  overlap_mean  3B_added_darkness")
    for pressure in [0., 0.07, 0.14, 0.28, 0.42, 0.56, 0.70, 0.84, 1.]:
        server.call("draw_curves", **cid, strokes=[dict(hard, pressure=[pressure]*2)])
        first = center()
        server.call("draw_curves", **cid, strokes=[soft])
        both = center()
        delta = mean(first)-mean(both)
        if pressure == 0 and (first != blank or both != control):
            raise ValueError("Zero pressure changed the later stroke")
        if previous and not (mean(first) < previous[0] and 0 < delta < previous[1]):
            raise ValueError(f"Unexpected pressure response at {pressure}")
        previous = mean(first), delta
        print(f"{pressure:8.2f} {mean(first):8.2f} {mean(both):13.2f} {delta:18.2f}")
        server.call("undo", **cid)
        if center() != first:
            raise ValueError("Undo changed the 8H stroke")
        server.call("undo", **cid)
        if center() != blank:
            raise ValueError("Undo failed to restore the paper")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    server = suite["Server"](parser.parse_args().binary.resolve())
    try:
        server.rpc("initialize", protocolVersion="2025-06-18", capabilities={},
                   clientInfo=dict(name="pressure-study", version="1"))
        server.rpc("notifications/initialized")
        with tempfile.TemporaryDirectory() as directory:
            sweep(server, directory)
    finally:
        server.close()
