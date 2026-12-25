"""Exercise the local MCP with isolated test licenses. No billing service is contacted."""
import argparse
import base64
from contextlib import contextmanager
import json
import os
from pathlib import Path
import runpy
import subprocess
import tempfile
from uuid import uuid4

from PIL import Image

Server = runpy.run_path(str(Path(__file__).with_name("test-figure-mcp.py")))["Server"]


class PlanServer(Server):
    @staticmethod
    def check_manifest(root):
        # A pre-rename binary can advertise the same server name and version.
        if not (root / "project.storyseed").is_file():
            raise AssertionError("Expected project.storyseed after save_project. Check the native binary path.")

    def __init__(self, binary, pro):
        env = {k: v for k, v in os.environ.items() if not k.startswith("STORYSEED_")}
        env.update(STORYSEED_LICENSE_PROVIDER="offline", STORYSEED_OFFLINE_KEY=uuid4().hex)
        if pro:
            env["STORYSEED_LICENSE_KEY"] = env["STORYSEED_OFFLINE_KEY"]
        self.proc = subprocess.Popen([binary], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=env)
        self.seq = 0

    def denied(self, tool, **args):
        result = self.rpc("tools/call", name=tool, arguments=args)
        assert result.get("isError") and "Pro" in result["content"][0]["text"], result


@contextmanager
def session(binary, pro=False):
    server = PlanServer(binary, pro)
    try:
        server.rpc("initialize", protocolVersion="2025-06-18", capabilities={},
                   clientInfo=dict(name="plans", version="1"))
        server.rpc("notifications/initialized")
        yield server
    finally:
        server.close()


def exports(s, page, pro):
    for fmt in ("png", "jpeg", "webp"):
        for requested in (None, 1, 2, 4):
            opts = dict(composition_id=page)
            if requested:
                opts["supersampling"] = requested
            filename = f"sample-{pro}-{requested}.{fmt}"
            if not pro and requested in (2, 4):
                s.denied("export", **opts, format=fmt)
                s.denied("export_composition", **opts, filename=filename)
                continue
            expected = requested or (2 if pro and fmt == "png" else 1)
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
        assert s.call("get_project_info")["license_tier"] == "free"
        first = s.call("create_composition", name="first", **small)["composition_id"]
        s.call("draw_curves", composition_id=first, strokes=[
            dict(brush="graphite", paper="sketch", points=[[10, 80], [50, 25], [92, 45]])])
        original = s.call("get_canvas", composition_id=first)
        exports(s, first, False)
        second = s.call("create_composition", name="second",
                        **(dict(resolution="8k") if large else small))["composition_id"]
        if large:
            s.call("draw_curves", composition_id=second, strokes=[
                dict(brush="graphite", points=[[40, 80], [55, 42], [70, 20]])])
        s.denied("create_composition", name="third", **small)
        s.call("save_project")
        s.check_manifest(root)
    with session(binary) as s:
        assert s.call("open_project", project_root=str(root))["composition_count"] == 2
        assert s.call("get_canvas", composition_id=first) == original
        saved = s.call("export_composition", composition_id=second, filename="native.png")
        with Image.open(saved["path"]) as im:
            assert im.size == ((7680, 4320) if large else (96, 64))
            if large:
                assert im.getchannel("A").getbbox()
        assert not list((root / "exports").glob("sample-False-[24].*"))
    with session(binary, pro=True) as s:
        s.call("open_project", project_root=str(root))
        assert s.call("get_project_info")["license_tier"] == "pro"
        exports(s, first, True)
        third = s.call("create_composition", name="third", **small)["composition_id"]
        s.call("save_project")
    with session(binary) as s:
        assert s.call("open_project", project_root=str(root))["composition_count"] == 3
        s.denied("create_composition", name="extra", **small)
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
    print("Free / Pro / downgrade OK, including 8K" if args.large else "Free / Pro / downgrade OK")
