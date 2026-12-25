"""Compare graphite pressure and paper contact using local recipes and stdio MCP."""
import argparse
from collections import Counter
import io
import json
from pathlib import Path
import runpy
import tempfile

from PIL import Image


suite = runpy.run_path(str(Path(__file__).with_name("test-graphite-mcp.py")))
bands = runpy.run_path(str(Path(__file__).with_name("check-graphite-cursor.py")))["bands"]
examples = suite["EXAMPLES"]


def recipe(name):
    path = examples / f"graphite-{name}.json"
    return json.loads(path.read_text(encoding="utf8"))["strokes"]


def darkness(image):
    return sum(255-pixel for pixel in image.tobytes())


def verify_recipes():
    original = recipe("guided-1")
    revised = recipe("gesture")
    if revised != [dict(s, touch="gesture") for s in original]:
        raise ValueError("Expected exactly one setting to change on the five blades")
    snapshots = examples.parent / "studies" / "graphite-gesture"
    for path in (examples / "graphite-guided-1.png", snapshots / "gesture-first.png",
                 snapshots / "gesture-second.png", examples / "graphite-gesture.png"):
        with Image.open(path) as image:
            gray = image.convert("L")
            groups = Counter(bands(gray, row) for row in range(349, 432))
            print(path.stem, "darkness", darkness(gray), "bands", dict(sorted(groups.items())))
    sheet = recipe("gesture-sheet")
    if len(sheet) != 6 or sheet[3:] != [
        dict(s, touch="gesture", points=[[x, y+318] for x, y in s["points"]])
        for s in sheet[:3]
    ]:
        raise ValueError("Different paths in the two sheet rows")
    bamboo = recipe("bamboo")
    if not all(s["brush"] == "graphite" for s in bamboo):
        raise ValueError("Only graphite is allowed in the study")
    print("bamboo", len(bamboo), Counter(s.get("touch", "pressure") for s in bamboo))


def compare(server, size):
    with tempfile.TemporaryDirectory() as directory:
        server.call("create_project", project_name="gesture", parent_dir=directory)
        page = server.call("create_composition", name="study", width=size, height=size, background="#FFFFFF")
        cid = dict(composition_id=page["composition_id"])
        blank = server.call("get_canvas", **cid)

        def render(stroke):
            server.call("draw_curves", **cid, strokes=[stroke])
            data = server.call("get_canvas", **cid)
            server.call("undo", **cid)
            with Image.open(io.BytesIO(data)) as image:
                return image.convert("L")

        # Keep both elbows and the straight path centred at the same paper
        # location. The two legs are equal in length. Compare the centre
        # square for the two pressure profiles on each identical path.
        w = size//32
        c = size//2
        for grain in (0, 0.75):
            gains = []
            for end in ([90, 50], [50, 10], [50, 90]):
                mark = dict(brush="graphite", grade="2b", paper="medium", width=1.2,
                            grain=grain, points=[[10, 50], [50, 50], end], corners=[2])
                readings = []
                for touch in ("taper", "gesture"):
                    gray = render(dict(mark, touch=touch))
                    readings.append(darkness(gray.crop((c-w, c-w, c+w, c+w))))
                gains.append(readings[1] / readings[0])
            print(size, "grain", grain, "gesture/taper at straight, up and down turns",
                  [round(g, 3) for g in gains])
            if not gains[0] < min(gains[1:]):
                raise ValueError("Missing relative accent at the turn")
        if server.call("get_canvas", **cid) != blank:
            raise ValueError("Undo did not restore the paper")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    options = parser.parse_args()
    verify_recipes()
    server = suite["Server"](options.binary.resolve())
    try:
        server.rpc("initialize", protocolVersion="2025-06-18", capabilities={},
                   clientInfo=dict(name="gesture", version="1"))
        server.rpc("notifications/initialized")
        for size in (320, 640, 960):
            compare(server, size)
    finally:
        server.close()


if __name__ == "__main__":
    main()
