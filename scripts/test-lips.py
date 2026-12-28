"""Test mouth motion and project casting without model downloads or a GPU."""
import argparse
import base64
import io
import json
from pathlib import Path
import runpy
import struct
import tempfile
import wave

from PIL import Image, ImageChops

session = runpy.run_path(str(Path(__file__).with_name("test-plan-boundaries.py")))["session"]


def frame(server, cid, index):
    reply = server.rpc("tools/call", name="preview_frame",
                       arguments={"composition_id": cid, "frame": index})
    info, png = reply["content"]
    data = json.loads(info["text"])
    pixels = Image.open(io.BytesIO(base64.b64decode(png["data"]))).convert("RGB")
    return data["mouths"], pixels


def verify(binary, parent):
    # Four equal sections: silence, low level, high level, silence.
    with wave.open(str(parent / "levels.wav"), "wb") as wav:
        wav.setparams((1, 2, 8000, 0, "NONE", ""))
        for level in (0, 1200, 14000, 0):
            wav.writeframes(struct.pack("<hh", level, -level) * 1000)
    with session(binary) as s:
        s.call("create_project", parent_dir=str(parent), project_name="test")
        cid = s.call("create_composition", name="actors", width=640, height=360)["composition_id"]
        asset = s.call("import_asset", path=str(parent / "levels.wav"))["asset_id"]
        assert not s.call("get_media")["cast"]
        for engine, voice in [("qwen", "vivian"), ("kokoro", "3")]:
            s.call("set_voices", engine=engine, voices={"a": voice})
        assert s.rpc("tools/call", name="set_voices",
                     arguments=dict(engine="qwen", voices={"a": "3"}))["isError"]
        cast = s.call("get_media")["cast"]
        assert cast == {"qwen": {"a": "vivian"}, "kokoro": {"a": "3"}}
        actors = [dict(id="a", x=25, ground=90, height=70),
                  dict(id="b", x=75, ground=90, height=70, mirror=True)]
        lines = [dict(character="a", source=asset, delay=.25),
                 dict(character="b", source=asset, delay=1.5)]
        timeline = dict(fps=24, frames=60, actors=actors, dialogue=lines)
        s.call("set_timeline", composition_id=cid, timeline=timeline)
        for bad in [dict(character="unknown"), dict(source="../levels.wav"),
                    dict(delay=-.01), dict(delay=1.51)]:
            request = dict(composition_id=cid, timeline=dict(timeline, dialogue=[dict(lines[0], **bad)]))
            assert s.rpc("tools/call", name="set_timeline", arguments=request)["isError"]
        for bad in [lines * 3, [lines[0], dict(lines[0], delay=.7)]]:
            request = dict(composition_id=cid, timeline=dict(timeline, dialogue=bad))
            assert s.rpc("tools/call", name="set_timeline", arguments=request)["isError"]
        s.call("save_project")
        rest = frame(s, cid, 0)[1]
        for who, offset, x in [("a", 6, 160), ("b", 36, 480)]:
            for j, level in [(15, 8), (3, 0), (9, 2), (21, 0)]:
                mouths, pixels = frame(s, cid, offset + j)
                assert mouths == {who: level}, mouths
                box = ImageChops.difference(pixels, rest).getbbox()
                if level:
                    assert box and x-10 <= box[0] < box[2] <= x+10 and 135 < box[1] < box[3] < 155, box
                else:
                    assert box is None
        before = frame(s, cid, 21)[1]
    with session(binary) as s:
        s.call("open_project", project_root=str(parent / "test"))
        assert s.call("get_media")["cast"] == cast
        assert frame(s, cid, 21)[1].tobytes() == before.tobytes()
        assert s.call("set_voices", engine="qwen", voices={})["cast"] == {"kokoro": {"a": "3"}}
        assert frame(s, cid, 21)[1].tobytes() == before.tobytes()
        print("PASS: cast, invalid edits, silence, speaker isolation, mirrored actor, seek and reload")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("binary")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        verify(str(Path(args.binary).resolve()), Path(tmp))
