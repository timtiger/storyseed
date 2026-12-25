"""Replay the graphite studies through the local stdio server (Python 3.10+, Pillow)."""
import argparse
import io
import json
from pathlib import Path
import runpy
import tempfile

from PIL import Image

Server = runpy.run_path(str(Path(__file__).with_name("test-figure-mcp.py")))["Server"]
EXAMPLES = Path(__file__).resolve().parents[1] / "docs" / "examples"


def check(server, directory, image):
    stem = image.stem.removesuffix("-v1")
    args = json.loads((EXAMPLES / f"{stem}.json").read_text(encoding="utf8"))
    if image.stem.endswith("-v1"):
        for stroke in args["strokes"]:
            stroke["touch"] = "classic"
    expected = Image.open(image).convert("RGBA")
    server.call("create_project", project_name=image.stem, parent_dir=directory)
    comp = server.call("create_composition", name=stem, width=expected.width,
                       height=expected.height, background="#FFFFFF")
    cid = dict(composition_id=comp["composition_id"])
    args.update(cid)
    blank = server.call("get_canvas", **cid)
    preview = server.call("draw_curves", **args, preview_only=True)
    assert server.call("get_canvas", **cid) == blank, "preview drew on the page"
    result = server.call("draw_curves", **args)
    assert result["strokes"] == preview["strokes"], image
    png = server.call("get_canvas", **cid)
    actual = Image.open(io.BytesIO(png)).convert("RGBA")
    assert expected.size == actual.size and expected.tobytes() == actual.tobytes(), image
    server.call("undo", **cid)
    assert server.call("get_canvas", **cid) == blank, "incomplete undo"
    server.call("redo", **cid)
    assert server.call("get_canvas", **cid) == png, "redo changed output"
    print(f"{image.name}: {result['stroke_count']} strokes, pixel match, undo/redo OK")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("run without -O to enable checks")
    recipes = sorted(EXAMPLES.glob("graphite*.json"))
    assert recipes, "missing graphite recipes"
    for recipe in recipes:
        images = [recipe.with_suffix(".png")]
        previous = recipe.with_name(recipe.stem + "-v1.png")
        if previous.exists():
            images.append(previous)
        for image in images:
            server = Server(args.binary.resolve())
            try:
                server.rpc("initialize", protocolVersion="2025-06-18", capabilities={},
                           clientInfo=dict(name="graphite-tests", version="1"))
                server.rpc("notifications/initialized")
                with tempfile.TemporaryDirectory() as directory:
                    check(server, directory, image)
            finally:
                server.close()


if __name__ == "__main__":
    main()
