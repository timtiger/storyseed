"""Compare graphite motions on exactly the same pixels. Requires Pillow and Python 3.10+."""
import argparse
import io
import json
from pathlib import Path
import runpy
from statistics import mean, pstdev
import tempfile

from PIL import Image

Server = runpy.run_path(str(Path(__file__).with_name("test-figure-mcp.py")))["Server"]
EXAMPLES = Path(__file__).resolve().parents[1] / "docs" / "examples"


def measure(png):
    with Image.open(io.BytesIO(png)) as picture:
        gray = picture.convert("L")
    # Twelve non-overlapping strips, centred at the original stroke locations.
    pixels = gray.load()
    offsets, centers, totals = [], [], []
    for y in range(42, 373, 30):
        total = along = cross = middle = 0
        for x in range(55, 435):
            for j in range(y - 14, y + 14):
                darkness = 255 - pixels[x, j]
                total += darkness
                along += darkness * (x + 0.5 - 55)
                if 225 <= x < 265:
                    cross += darkness * (j + 0.5 - y)
                    middle += darkness
        offsets.append(cross / middle)
        centers.append(along / total)
        totals.append(total)
    print("midpoint SD (px), darkness centroid SD (px), mean darkness sum:",
          *(round(v, 2) for v in (pstdev(offsets), pstdev(centers), mean(totals))))
    return pstdev(offsets), pstdev(centers), mean(totals)


def compare(server, paper):
    recipe = json.loads((EXAMPLES / "graphite-hand-sheet.json").read_text(encoding="utf8"))
    line = dict(recipe["strokes"][0], paper=paper)
    with tempfile.TemporaryDirectory() as directory:
        server.call("create_project", project_name="hand", parent_dir=directory)
        canvas = server.call("create_composition", name="lines", width=490, height=414,
                             background="#FFFFFF")
        cid = dict(composition_id=canvas["composition_id"])
        blank = server.call("get_canvas", **cid)

        def run(amount, seed):
            stroke = dict(line, hand=amount, seed=seed)
            anchors = server.call("draw_curves", **cid, units="px", strokes=[stroke])["strokes"]
            png = server.call("get_canvas", **cid)
            server.call("undo", **cid)
            if server.call("get_canvas", **cid) != blank:
                raise ValueError("Unexpected ink after undo")
            return anchors, png

        base = run(0, 17)
        print(paper, "control")
        control = measure(base[1])
        for seed in (17, 23, 41):
            result = run(0.9, seed)
            if result[0] != base[0] or result != run(0.9, seed):
                raise ValueError("Anchor or seeded replay mismatch")
            print(paper, "seed", seed)
            spread, centroid, darkness = measure(result[1])
            if spread <= control[0] or centroid <= control[1] or not 0.8 < darkness/control[2] < 1.2:
                raise ValueError("Expected more variation at comparable mean darkness")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    server = Server(parser.parse_args().binary.resolve())
    try:
        server.rpc("initialize", protocolVersion="2025-06-18", capabilities={},
                   clientInfo=dict(name="hand-study", version="1"))
        server.rpc("notifications/initialized")
        for paper in ("medium", "smooth"):
            compare(server, paper)
    finally:
        server.close()
