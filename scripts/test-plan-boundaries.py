"""Verify local multi-canvas projects, asset import and export sampling."""
import argparse
import base64
from contextlib import contextmanager
import json
from pathlib import Path
import runpy
import tempfile

from PIL import Image

Server = runpy.run_path(str(Path(__file__).with_name("test-figure-mcp.py")))["Server"]


class ProjectServer(Server):
    @staticmethod
    def check_manifest(root):
        # A pre-rename binary can advertise the same server name and version.
        if not (root / "project.storyseed").is_file():
            raise AssertionError("Expected project.storyseed after save_project. Check the native binary path.")

@contextmanager
def session(binary):
    server = ProjectServer(binary)
    try:
        server.rpc("initialize", protocolVersion="2025-06-18", capabilities={},
                   clientInfo=dict(name="projects", version="1"))
        server.rpc("notifications/initialized")
        yield server
    finally:
        server.close()


def exports(s, page):
    for fmt in ("png", "jpeg", "webp"):
        for requested in (None, 1, 2, 4):
            opts = dict(composition_id=page)
            if requested:
                opts["supersampling"] = requested
            filename = f"sample-{requested}.{fmt}"
            expected = requested or 1
            image = s.rpc("tools/call", name="export", arguments=dict(**opts, format=fmt))
            meta = json.loads(image["content"][0]["text"])
            file = s.call("export_composition", **opts, filename=filename)
            assert meta["supersampling"] == file["supersampling"] == expected
            data = next(c["data"] for c in image["content"] if c["type"] == "image")
            assert base64.b64decode(data) == Path(file["path"]).read_bytes()


def verify(binary, directory, large):
    root = Path(directory) / "series"
    small = dict(width=96, height=64)
    with session(binary) as s:
        s.call("create_project", project_name=root.name, parent_dir=directory)
        assert "license_tier" not in s.call("get_project_info")
        first = s.call("create_composition", name="first", **small)["composition_id"]
        s.call("draw_curves", composition_id=first, strokes=[
            dict(brush="graphite", paper="sketch", points=[[10, 80], [50, 25], [92, 45]])])
        original = s.call("get_canvas", composition_id=first)
        exports(s, first)
        second = s.call("create_composition", name="second",
                        **(dict(resolution="8k") if large else small))["composition_id"]
        if large:
            s.call("draw_curves", composition_id=second, strokes=[
                dict(brush="graphite", points=[[40, 80], [55, 42], [70, 20]])])
        third = s.call("create_composition", name="third", **small)["composition_id"]
        asset = s.call("import_asset", filename="image.png", data_base64=base64.b64encode(original).decode())
        assert asset["asset_id"]
        assert s.rpc("tools/call", name="export", arguments=dict(composition_id=first, format="png", supersampling=3))["isError"]
        s.call("save_project")
        s.check_manifest(root)
    with session(binary) as s:
        assert s.call("open_project", project_root=str(root))["composition_count"] == 3
        assert s.call("get_canvas", composition_id=first) == original
        saved = s.call("export_composition", composition_id=second, filename="native.png")
        with Image.open(saved["path"]) as im:
            assert im.size == ((7680, 4320) if large else (96, 64))
            if large:
                assert im.getchannel("A").getbbox()
        s.call("draw_curves", composition_id=third, strokes=[dict(points=[[10, 10], [90, 90]])])
        s.call("save_project")
        s.call("export_composition", composition_id=third, filename="third.png")
    with session(binary) as s:
        assert s.call("open_project", project_root=str(root))["composition_count"] == 3
        assert s.call("get_canvas", composition_id=first) == original
        assert s.call("get_canvas", composition_id=third) == (root / "exports/third.png").read_bytes()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--large", action="store_true", help="Include native 8K project round trip")
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    with tempfile.TemporaryDirectory() as directory:
        verify(args.binary.resolve(), directory, args.large)
    print("Project / import / sampling OK, including 8K" if args.large else "Project / import / sampling OK")
