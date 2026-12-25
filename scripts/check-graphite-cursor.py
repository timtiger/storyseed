"""Score saved Cursor responses without network access. Render checks live in test-graphite-mcp.py."""

import argparse
from collections import Counter
from itertools import product
import json
from pathlib import Path
import runpy
from statistics import median, pstdev
import tempfile

from PIL import Image


DOCS = Path(__file__).resolve().parents[1] / "docs"
EXAMPLES = DOCS / "examples"


def window(image, cx, cy):
    return [image.getpixel((x, y)) for x in range(cx-20, cx+20) for y in range(cy-20, cy+20)]


def bands(gray, y):
    # Merge one-pixel breaks so a single bit of paper grain doesn't count
    # as a separate blade. The threshold and rows are identical for all runs.
    pixels = [x for x in range(gray.width) if gray.getpixel((x, y)) < 245]
    return int(bool(pixels)) + sum(b-a > 2 for a, b in zip(pixels, pixels[1:]))


def cross(strokes, image):
    vertical, horizontal = strokes
    if vertical["points"] != [[50, 15], [50, 85]] or horizontal["points"] != [[15, 50], [85, 50], [15, 50]]:
        raise ValueError("Unexpected crossing geometry")
    if [s["grade"] for s in strokes] != ["8h", "3b"]:
        raise ValueError("Unexpected lead order")
    for s in strokes:
        if (s["tip"], s["paper"], s["width"], s["pressure"]) != (
                "flat", "smooth", 16, [0.28]*len(s["points"])):
            raise ValueError("Unexpected contact settings")
    control = EXAMPLES / "graphite-cross-imprint.json"
    derived = json.loads(control.read_text(encoding="utf8"))
    if derived["strokes"] != [dict(vertical, imprint=True), horizontal]:
        raise ValueError("Imprint control changed the model coordinates")
    with Image.open(control.with_suffix(".png")) as im:
        revised = im.convert("L")
    for label, point in [("8H", (320, 180)), ("3B", (180, 320)), ("intersection", (320, 320))]:
        a, b = [window(gray, *point) for gray in (image, revised)]
        if label == "3B" and a != b:
            raise ValueError("Soft mark changed outside the underdrawing")
        print(f"{label} median {median(a)} -> {median(b)}, stdev {pstdev(a):.1f} -> {pstdev(b):.1f}")


def ladder(strokes, image):
    if [s["grade"] for s in strokes] != ["4h", "hb", "2b", "6b"]:
        raise ValueError("Unexpected ladder grades")
    levels = []
    for i, s in enumerate(strokes, 1):
        if (s["tip"], s["paper"], s["points"], s["pressure"], s["width"]) != (
                "flat", "smooth", [[15, i*20], [85, i*20]], [0.28, 0.28], 6):
            raise ValueError("Unexpected ladder geometry or pressure")
        levels.append(median(image.getpixel((x, i*128)) for x in range(160, 480)))
    print("grade medians", levels)
    if not all(a > b for a, b in zip(levels, levels[1:])):
        raise ValueError("Grades failed to darken in order")


def grass(strokes, image):
    roots = {tuple(s["points"][0]) for s in strokes}
    if len(roots) != 1 or len(strokes) != 5:
        raise ValueError("Expected five blades sharing one root")
    x, y = roots.pop()
    tips = [s["points"][-1] for s in strokes]
    print("root", (x, y), "tips", tips, "up and right",
          sum(tx > x and ty < y for tx, ty in tips),
          "visible groups", {row: bands(image, row) for row in (345, 390)})
    if (x, y) == (50, 74):
        # Middle half of the shortest original blade's vertical extent
        # (y=74 to y=48). Freeze these rows across edits of the same root.
        counts = Counter(bands(image, row) for row in range(349, 432))
        print("rows 349..431, visible groups -> rows", dict(sorted(counts.items())))


def feedback(binary, task, guided):
    """Check the recorded prompts and responses without calling Cursor again."""
    suite = runpy.run_path(str(Path(__file__).with_name("test-graphite-mcp.py")))
    server = suite["Server"](binary.resolve())
    goal = dict(count=5, direction="up_right", shared_start=True, separate=True)

    def compact(value):
        return json.dumps(value, separators=(",", ":"), ensure_ascii=False)

    def preview(recipe):
        return server.call("draw_curves", **recipe, preview_only=True, check=goal)["check"]

    def read(name):
        return json.loads((EXAMPLES / name).read_text(encoding="utf8"))

    def geometry(recipe):
        return [(s["points"][0], s["width"]) for s in recipe["strokes"]]

    try:
        server.rpc("initialize", protocolVersion="2025-06-18", capabilities={},
                   clientInfo=dict(name="feedback", version="1"))
        server.rpc("notifications/initialized")
        with tempfile.TemporaryDirectory() as directory:
            server.call("create_project", project_name="feedback", parent_dir=directory)
            page = server.call("create_composition", name="test", width=640, height=640, background="#FFFFFF")
            cid = dict(composition_id=page["composition_id"])
            blank = server.call("get_canvas", **cid)
            original = read(task["result"])
            current = original
            report = preview(current)
            if report["issues"][0]["pairs"] != [[1, 2], [1, 5], [2, 5]]:
                raise ValueError("Unexpected crowding in original")
            wrong = preview(read("graphite-cursor-revised.json"))["issues"]
            if len(wrong) != 1 or wrong[0]["code"] != "direction" or wrong[0]["strokes"] != [1]:
                raise ValueError("Missed the reversed tip")
            if not preview(read("graphite-cursor-final.json"))["ok"]:
                raise ValueError("False alarm in manual feedback control")
            index = "graphite-feedback.json"
            if guided:
                index = "graphite-guided.json"
                goal["suggest"] = True
                report = preview(current)
            rows = json.loads((DOCS / index).read_text(encoding="utf8"))
            for row in rows:
                if not (row["prompt"].startswith(task["prompt"]) and
                        row["prompt"].endswith(compact(current) + " 引擎反馈 " + compact(report))):
                    raise ValueError("Prompt differs from the preceding recipe or live MCP report")
                if guided:
                    expected = json.loads(compact(current))
                    for edit in report["suggestion"]["replace_points"]:
                        expected["strokes"][edit["stroke"]-1]["points"] = edit["points"]
                    if not preview(expected)["ok"]:
                        raise ValueError("Suggested edit did not pass a second preview")
                current = read(row["result"])
                if guided and current != expected:
                    raise ValueError("Model did not apply the exact suggestion")
                report = preview(current)
                if report != row["check"] or geometry(original) != geometry(current):
                    raise ValueError(f"Changed report, starts or widths in {row['result']}")
                print(row["result"], report)
                with Image.open((EXAMPLES / row["result"]).with_suffix(".png")) as image:
                    grass(current["strokes"], image.convert("L"))
            if server.call("get_canvas", **cid) != blank:
                raise ValueError("Preview changed the canvas")
    finally:
        server.close()


def transfer(binary):
    """Recheck every proposed edit on synthetic fans with varying proportions."""
    suite = runpy.run_path(str(Path(__file__).with_name("test-graphite-mcp.py")))
    server = suite["Server"](binary.resolve())
    try:
        server.rpc("initialize", protocolVersion="2025-06-18", capabilities={},
                   clientInfo=dict(name="fan-study", version="1"))
        server.rpc("notifications/initialized")
        for width, height in [(640, 640), (800, 400), (400, 800)]:
            with tempfile.TemporaryDirectory() as directory:
                server.call("create_project", project_name="layout", parent_dir=directory)
                page = server.call("create_composition", name="test", width=width, height=height,
                                   background="#FFFFFF")
                for count in (3, 5, 7):
                    passed = 0
                    for dx, dy, size in product([1, -1], [1, -1], [0.6, 1., 2.]):
                        direction = ("down" if dy > 0 else "up") + ("_right" if dx > 0 else "_left")
                        strokes = [
                            dict(brush="graphite", width=size, touch="taper",
                                 points=[[50, 50], [50+dx*(6+i*0.1), 50+dy*17], [50+dx*14, 50+dy*(36+i)]])
                            for i in range(count)
                        ]
                        check = dict(separate=True, shared_start=True, direction=direction,
                                     count=count, suggest=True)
                        args = dict(composition_id=page["composition_id"], preview_only=True,
                                    check=check, strokes=strokes)
                        report = server.call("draw_curves", **args)["check"]
                        if [issue["code"] for issue in report["issues"]] != ["crowded"]:
                            raise ValueError("Expected crowding only")
                        if "suggestion" not in report:
                            continue
                        for edit in report["suggestion"]["replace_points"]:
                            strokes[edit["stroke"]-1]["points"] = edit["points"]
                        if not server.call("draw_curves", **args)["check"]["ok"]:
                            raise ValueError("Invalid suggested points")
                        passed += 1
                    print(f"{width}x{height}, {count} strokes: {passed}/12 solved, {12-passed} without suggestion")
    finally:
        server.close()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, help="Also verify automatic feedback via local MCP")
    options = parser.parse_args()
    rows = json.loads((DOCS / "graphite-cursor.json").read_text(encoding="utf8"))
    for row in rows:
        path = EXAMPLES / row["result"]
        args = json.loads(path.read_text(encoding="utf8"))
        if args["composition_id"] != "cmp_001" or any(s["brush"] != "graphite" for s in args["strokes"]):
            raise ValueError("Invalid composition or brush")
        with Image.open(path.with_suffix(".png")) as im:
            if im.size != (640, 640):
                raise ValueError("Expected a square 640-pixel page")
            print(row["case"], row["model"])
            check = {"cross": cross, "ladder": ladder}.get(row["case"], grass)
            check(args["strokes"], im.convert("L"))
    if options.binary:
        task = next(row for row in rows if row["case"] == "grass")
        for guided in (False, True):
            feedback(options.binary, task, guided)
        transfer(options.binary)


if __name__ == "__main__":
    main()
