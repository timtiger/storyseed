"""Verify an editable animation through the offline MCP. Optional --demo keeps a new project."""
import argparse
import base64
import copy
import io
import json
from pathlib import Path
import runpy
import subprocess
import tempfile
import time

from PIL import Image, ImageChops

session = runpy.run_path(str(Path(__file__).with_name("test-plan-boundaries.py")))["session"]
example = Path(__file__).resolve().parents[1] / "docs/examples/window-friends.json"


def preview(server, cid, frame):
    result = server.rpc("tools/call", name="preview_frame", arguments=dict(composition_id=cid, frame=frame))
    assert not result.get("isError"), result
    info, image = result["content"]
    assert json.loads(info["text"])["frame"] == frame
    return base64.b64decode(image["data"])


def reject(server, tool, **args):
    result = server.rpc("tools/call", name=tool, arguments=args)
    assert result.get("isError"), tool


def verify(binary, root, full):
    width, height = (1280, 720) if full else (576, 324)
    timeline = json.loads(example.read_text(encoding="utf-8"))
    with session(binary) as server:
        tools = {tool["name"] for tool in server.rpc("tools/list")["tools"]}
        assert {"set_timeline", "preview_frame", "export_video"} <= tools
        server.call("create_project", parent_dir=str(root.parent), project_name=root.name)
        cid = server.call("create_composition", name="friends", starter="interior",
                          width=width, height=height)["composition_id"]
        opts = dict(composition_id=cid)
        background = server.call("get_canvas", **opts)
        reject(server, "preview_frame", **opts, frame=0)
        server.call("set_timeline", **opts, timeline=timeline)
        frames = {i: preview(server, cid, i) for i in [0, 38, 155, 239]}
        assert frames[0] == frames[239] and len(set(frames.values())) == 3
        reject(server, "preview_frame", **opts, frame=240)
        reject(server, "set_timeline", **opts)
        reject(server, "set_timeline", **opts, timeline=timeline, clear=True)
        invalid = copy.deepcopy(timeline)
        invalid["actors"][0]["actions"][1]["end"] = 241
        reject(server, "set_timeline", **opts, timeline=invalid)
        assert preview(server, cid, 38) == frames[38]
        server.call("save_project")

    with session(binary) as server:
        server.call("open_project", project_root=str(root))
        saved = server.call("get_composition_info", **opts)["timeline"]
        assert saved["actors"][0]["actions"][1]["cycles"] == 3
        assert all(preview(server, cid, i) == png for i, png in frames.items())
        assert server.call("get_canvas", **opts) == background
        saved["actors"][0]["actions"][1]["cycles"] = 2
        server.call("set_timeline", **opts, timeline=saved)
        for i in (0, 155, 239):
            assert preview(server, cid, i) == frames[i]
        before, after = [Image.open(io.BytesIO(p)).convert("RGB")
                         for p in (frames[38], preview(server, cid, 38))]
        diff = ImageChops.difference(before, after).getbbox()
        assert diff and diff[2] < width // 2, diff
        server.call("save_project")

    with session(binary) as server:
        server.call("open_project", project_root=str(root))
        assert server.call("get_composition_info", **opts)["timeline"] == saved
        for bad in ("../bad.mp4", "bad.png", "sub/bad.mp4"):
            reject(server, "export_video", **opts, filename=bad)
        start = time.monotonic()
        movie = server.call("export_video", **opts, filename="friends.mp4")
        assert movie["encoder"] == "openh264"
        print(f'{movie["frames"]} frames in {time.monotonic() - start:.2f}s, {movie["bytes"]} bytes')
        path = root / "exports/friends.mp4"
        assert Path(movie["path"]).samefile(path)
        content = path.read_bytes()
        reject(server, "export_video", **opts, filename=path.name)
        assert path.read_bytes() == content and list(path.parent.iterdir()) == [path]
        meta = json.loads(subprocess.check_output([
            "ffprobe", "-v", "error", "-count_frames", "-show_streams", "-of", "json", path]))
        stream, = meta["streams"]
        assert (stream["codec_name"], stream["width"], stream["height"]) == ("h264", width, height)
        assert stream["r_frame_rate"] == "24/1" and int(stream["nb_read_frames"]) == 240
        assert float(stream["duration"]) == 10
        subprocess.run(["ffmpeg", "-v", "error", "-xerror", "-i", path, "-f", "null", "-"], check=True)
        # Compare the actual edited video frame against the preview, allowing H.264 chroma loss.
        raw = subprocess.check_output(["ffmpeg", "-v", "error", "-i", path, "-vf", "select=eq(n\\,38)",
                                       "-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"])
        decoded = Image.frombytes("RGB", (width, height), raw)
        assert ImageChops.difference(decoded, after).convert("L").resize((1, 1)).getpixel((0, 0)) < 8
        if full:
            (root / "exports/preview.png").write_bytes(preview(server, cid, 193))
        server.call("set_timeline", **opts, clear=True)
        reject(server, "preview_frame", **opts, frame=0)
        assert server.call("get_canvas", **opts) == background
        # The in-memory clear is deliberately not saved.
    print("PASS: project reload, isolated edit, preview, MP4 decode, no overwrite, clear")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("binary", type=Path)
    parser.add_argument("--demo", type=Path, help="new directory for a 720p demo project")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        verify(args.binary.resolve(), args.demo.resolve() if args.demo else Path(tmp) / "film", bool(args.demo))
