"""Exercise edits, review UI, audio alignment and offline export over real MCP."""
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
from itertools import product
import argparse
import json
import os
import runpy
import shutil
import subprocess
import tempfile
import io
from PIL import Image
from urllib.parse import urlsplit, quote
from urllib.request import urlopen, Request
from urllib.error import HTTPError

session = runpy.run_path(str(Path(__file__).with_name("test-plan-boundaries.py")))["session"]


def reject(s, name, **args):
    assert s.rpc("tools/call", name=name, arguments=args).get("isError"), name


def check(path, seconds=4):
    data = subprocess.check_output(["ffprobe", "-v", "error", "-show_streams", "-show_format",
                                    "-of", "json", path])
    info = json.loads(data)
    assert abs(float(info["format"]["duration"]) - seconds) < 0.08, info["format"]
    subprocess.run(["ffmpeg", "-v", "error", "-xerror", "-i", path, "-f", "null", "-"], check=True)
    codecs = [stream["codec_name"] for stream in info["streams"]]
    print(path.name, codecs, path.stat().st_size)
    return codecs


def post(url, data):
    request = Request(url, data=json.dumps(data).encode(), headers={"Content-Type": "application/json"})
    return urlopen(request).read()


def check_preview(s, root, url, audio, temp):
    # Alternate red/blue stills at 115 ms per cut. Rounding each clip
    # independently gives 36 frames instead of the timeline's 41.
    assets = []
    for color in ["red", "blue"]:
        image = io.BytesIO()
        Image.new("RGB", (180, 320), color).save(image, "PNG")
        request = Request(url+"import?name="+quote("测试 "+color+".png"), data=image.getvalue())
        assets.append(json.load(urlopen(request))["asset_id"])
    clips = [dict(source=assets[i % 2], end=0.115) for i in range(12)]
    draft = dict(revision=1, edit=dict(clips=clips, size=[720, 1280], audio=dict(source=audio)))
    before = set((root/"exports").iterdir())
    path = Path(temp)/"preview.mp4"
    path.write_bytes(post(url+"rough-cut", draft))
    assert s.call("get_media")["revision"] == 1
    assert set((root/"exports").iterdir()) == before
    streams = json.loads(subprocess.check_output(
        ["ffprobe", "-v", "error", "-count_frames", "-show_streams", "-of", "json", path]))["streams"]
    video, sound = streams
    assert (video["width"], video["height"], video["nb_read_frames"]) == (360, 640, "41"), video
    assert abs(float(sound["duration"]) - 41/30) < 0.002, sound
    pixels = subprocess.check_output(["ffmpeg", "-v", "error", "-i", path, "-vf", "scale=1:1",
                                      "-pix_fmt", "rgb24", "-f", "rawvideo", "-"])
    for i in range(12):
        sample = int((i+0.5)*0.115*30)
        assert pixels[sample*3+(i%2)*2] > 200, i
    for invalid in ["../outside.wav", "bad.html", "bad.cmd", ".hidden.mp4"]:
        try:
            urlopen(Request(url+"import?name="+quote(invalid), data=b"invalid"))
            raise AssertionError("unexpectedly accepted " + invalid)
        except HTTPError as e:
            assert e.code == 400
    print("Preview preserved draft, 12 cuts, 41 frames aligned with stereo audio")
    return assets


def transitions(s, root, url, images, audio, temp):
    """Verify overlap, timed captions and summed tracks in actual decoded media."""
    rev = s.call("get_media")["revision"]
    tracks = [dict(source=audio, delay=delay, volume=0.15) for delay in [0, 0, 1, 3]]
    captions = [dict(start=0.2, end=0.8, text="你好！\nIt's 50% [a], 'b'"),
                dict(start=3, end=4, text="再见")]
    clips = [dict(source=image, end=2) for image in [*images, images[0]]]
    edit = dict(clips=clips, size=[180, 320], crossfade=0.5, tracks=tracks, captions=captions)
    for bad in [dict(crossfade=1), dict(tracks=tracks*2), dict(audio=tracks[0]),
                dict(captions=captions[::-1]), dict(captions=[dict(captions[0], end=5.1)]),
                dict(captions=[dict(captions[0], text=" ")]), dict(tracks=[dict(tracks[0], delay=5)])]:
        reject(s, "set_edit", revision=rev, edit=dict(edit, **bad))
    assert s.call("get_media")["revision"] == rev
    preview = Path(temp)/"overlap.mp4"
    preview.write_bytes(post(url+"rough-cut", dict(revision=rev, edit=edit)))
    rev = s.call("set_edit", revision=rev, edit=edit)["revision"]
    path = Path(s.call("export_edit", revision=rev, filename="overlap.mp4")["path"])
    assert check(path, 5) == ["h264", "aac"]
    for video in [path, preview]:
        frames = subprocess.check_output(["ffmpeg", "-v", "error", "-xerror", "-i", video,
                                          "-pix_fmt", "rgb24", "-f", "rawvideo", "-"])
        stride = 180*320*3
        assert len(frames) == stride*150, len(frames)
        for i in range(150):
            bottom = frames[i*stride+248*180*3:(i+1)*stride]
            assert (max(bottom[1::3]) > 135) == (6 <= i < 24 or 90 <= i < 120), i
        for i in [52, 97]:
            red, green, blue = frames[i*stride:i*stride+3]
            assert 80 < red < 180 and green < 15 and 80 < blue < 180, (i, red, green, blue)
    wav = s.call("export_edit", revision=rev, filename="overlap.wav")["path"]
    pcm = subprocess.check_output(["ffmpeg", "-v", "error", "-i", wav, "-f", "s16le", "-ac", "1", "-"])
    assert len(pcm) == 5 * 96000
    peaks = [max(map(abs, memoryview(pcm)[i*96000:(i+1)*96000].cast("h"))) for i in range(5)]
    assert peaks[1] == peaks[3] > 100 and abs(peaks[0]-2*peaks[1]) < 4, peaks
    assert peaks[2] == peaks[4] == 0, peaks
    assert not list((root/"exports").glob(".*"))
    print("Two dissolves, captions in preview/export and four tracks passed")


def full_length(s, images, audio):
    """Check every cut at the duration limit and listen for the last audio cue."""
    clips = [dict(source=images[i % 2], end=25) for i in range(12)]
    # Match the portrait fixtures so a 1x1 sample excludes black padding.
    edit = dict(clips=clips, audio=dict(source=audio, delay=299), size=[90, 160])
    revision = s.call("set_edit", revision=s.call("get_media")["revision"], edit=edit)["revision"]
    path = s.call("export_edit", revision=revision, filename="full-length.mp4")["path"]
    video, sound = json.loads(subprocess.check_output(
        ["ffprobe", "-v", "error", "-count_frames", "-show_streams", "-of", "json", path]))["streams"]
    assert int(video["nb_read_frames"]) == 9000
    assert all(abs(float(stream["duration"]) - 300) < 0.002 for stream in (video, sound))
    decode = ["ffmpeg", "-v", "error", "-xerror", "-i", path]
    pixels = subprocess.check_output(decode + ["-vf", "scale=1:1", "-pix_fmt", "rgb24", "-f", "rawvideo", "-"])
    assert len(pixels) == 9000 * 3
    for frame in range(9000):
        channel = 2 * ((frame // 750) % 2)
        assert pixels[3 * frame + channel] > 200, frame
    pcm = subprocess.check_output(decode + ["-f", "s16le", "-ac", "1", "-ar", "48000", "-"])
    # Allow for AAC pre-echo around the exact cut.
    assert not any(pcm[:int(298.9 * 96000)]) and any(pcm[299 * 96000:])
    print("300 seconds, 9000 frames, all cuts and final audio cue passed")


def matrix(s, root, url, video, audio):
    """Reopen converted files, mix original and added tracks, check concurrent writers."""
    inputs = ["exports/cut.mp4", "exports/convert.webm", "exports/convert.mov", "exports/convert.mkv"]
    sounds = [audio, "exports/audio.mp3", "exports/audio.m4a", "exports/audio.flac"]
    sizes = [[180, 320], [320, 180], [240, 240]]
    revision = s.call("get_media")["revision"]
    for i, (source, track, size) in enumerate(product(inputs, sounds, sizes)):
        edit = dict(clips=[dict(source=source, start=0.375, end=2.125),
                           dict(source=video, start=4, end=6.25)],
                    audio=dict(source=track, start=0.25, delay=2.5, volume=0.5),
                    original_volume=0.3, size=size)
        revision = s.call("set_edit", revision=revision, edit=edit)["revision"]
        name = f"combination-{i}.mp4"
        result = s.call("export_edit", revision=revision, filename=name)
        path = Path(result["path"])
        streams = json.loads(subprocess.check_output(
            ["ffprobe", "-v", "error", "-count_frames", "-show_streams", "-of", "json", path]))["streams"]
        v, a = streams
        assert [v["width"], v["height"]] == size and int(v["nb_read_frames"]) == 120, (i, v)
        assert abs(float(a["duration"])-4) < 0.005, (i, a)
        pcm = subprocess.check_output(["ffmpeg", "-v", "error", "-xerror", "-i", path,
                                       "-f", "s16le", "-ac", "1", "-ar", "48000", "-"])
        # The cut's original noise and the new track must both survive, with silence between.
        def peak(lo, hi):
            return max(map(abs, memoryview(pcm)[int(lo*96000):int(hi*96000)].cast("h")))
        assert peak(0.8, 1.4) > 80 and peak(2.6, 3.1) > 80, i
        assert peak(1.95, 2.4) < 16, i
    print("48 combinations passed with original and added audio")

    def concurrent_save(gain):
        payload = dict(revision=revision, edit=dict(edit, original_volume=gain))
        try:
            return json.loads(post(url+"edit", payload))["revision"]
        except HTTPError as error:
            assert error.code == 400 and b"edit changed" in error.read()
            return 0

    with ThreadPoolExecutor(max_workers=4) as pool:
        outcomes = list(pool.map(concurrent_save, [0.25, 0.5, 0.75, 1.0]))
    assert sorted(outcomes) == [0, 0, 0, revision+1], outcomes
    after = s.call("get_media")
    s.call("open_project", project_root=str(root))
    assert s.call("get_media")["edit"] == after["edit"]
    assert not list(root.glob(".save-*"))
    print("Concurrent save and reopen passed")
    return s.call("open_studio")["url"]


def verify(binary, root, wait, stress):
    source = Path("output/friends-offline/exports/friends.mp4").resolve()
    with tempfile.TemporaryDirectory() as temp, session(binary) as s:
        s.call("create_project", project_name=root.name, parent_dir=str(root.parent))
        cid = s.call("create_composition", name="Friends", starter="interior", width=640, height=360)["composition_id"]
        timeline = json.loads(Path("docs/examples/window-friends.json").read_text(encoding="utf8"))
        s.call("set_timeline", composition_id=cid, timeline=timeline)
        if not source.is_file():
            source = Path(s.call("export_video", composition_id=cid, filename="friends.mp4")["path"])
        # Non-musical noise fixture for precise delay, gain and silence tests.
        sound = Path(temp) / "test.wav"
        subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i",
                        "anoisesrc=color=pink:duration=1:seed=17", sound], check=True)
        video = s.call("import_asset", path=str(source))["asset_id"]
        audio = s.call("import_asset", path=str(sound))["asset_id"]
        edit = dict(clips=[dict(source=video, start=5, end=7), dict(source=video, start=1, end=3)],
                    audio=dict(source=audio, delay=1, volume=0.25), size=[640, 360])
        assert s.call("get_media")["revision"] == 0
        for bad in ["../test.mp4", "exports/../video.mp4", audio, "https://example.com/foo.mp4"]:
            reject(s, "set_edit", revision=0, edit=dict(clips=[dict(source=bad)]))
        reject(s, "set_edit", revision=0, edit=dict(edit, original_volume=-1))
        assert s.call("set_edit", revision=0, edit=edit)["revision"] == 1
        reject(s, "set_edit", revision=0, edit=edit)
        s.call("open_project", project_root=str(root))
        assert s.call("get_media")["edit"]["clips"] == edit["clips"]
        reject(s, "export_edit", revision=0, filename="stale.mp4")
        reject(s, "export_edit", revision=1, filename="../bad.mp4")
        for ext, expected in [("mp4", ["h264", "aac"]), ("wav", ["pcm_s16le"])]:
            out = s.call("export_edit", revision=1, filename=f"cut.{ext}")
            assert check(Path(out["path"])) == expected
            reject(s, "export_edit", revision=1, filename=f"cut.{ext}")
        wav = subprocess.check_output(["ffmpeg", "-v", "error", "-i", root/"exports/cut.wav",
                                       "-f", "s16le", "-ac", "1", "-"])
        assert len(wav) == 4 * 96000
        assert not any(wav[:96000]) and any(wav[96000:192000]) and not any(wav[192000:])
        url = s.call("open_studio")["url"]
        assert url == s.call("open_studio")["url"]
        assert b"StorySeed" in urlopen(url).read()
        assert json.load(urlopen(url+"state"))["revision"] == 1
        assert urlopen(url+"preview?id="+cid+"&frame=42").read().startswith(b"\x89PNG")
        assert "focus" not in json.load(urlopen(url+"state"))
        s.call("preview_frame", composition_id=cid, frame=37)
        snapshot = json.load(urlopen(url+"state"))
        assert snapshot["focus"] == {"id": cid, "frame": 37, "serial": 1}
        assert urlopen(url+"preview?id="+cid+"&frame=18").status == 200
        assert json.load(urlopen(url+"state"))["focus"] == snapshot["focus"]
        s.call("get_canvas", composition_id=cid, max_edge=100)
        assert json.load(urlopen(url+"state"))["focus"] == {"id": cid, "frame": None, "serial": 2}
        timeline["actors"][0]["color"] = "#123456"
        s.call("set_timeline", composition_id=cid, timeline=timeline)
        assert json.load(urlopen(url+"state"))["canvases"][0]["animation"] != snapshot["canvases"][0]["animation"]
        print("AI focus synchronized, browser scrubbing independent, camera cache updated")
        assert urlopen(Request(url+"media?source=exports/cut.mp4", headers={"Range": "bytes=0-15"})).status == 206
        body = json.dumps(dict(revision=1, edit=dict(clips=[dict(source="exports/cut.mp4")],
                                                    original_volume=0.5, size=[640, 360]))).encode()
        images = check_preview(s, root, url, audio, temp)
        for origin in ["http://example.invalid", "http://"+urlsplit(url).netloc]:
            try:
                response = urlopen(Request(url+"edit", data=body, headers={"Content-Type": "application/json",
                                                                         "Origin": origin}))
                assert "invalid" not in origin and json.load(response)["revision"] == 2
            except HTTPError as e:
                assert "invalid" in origin and e.code == 403
        assert s.call("get_media")["revision"] == 2
        reject(s, "set_edit", revision=1, edit=edit)
        reject(s, "convert_media", source=video, filename="no-sound.wav")
        reject(s, "convert_media", source=audio, filename="no-picture.mp4")
        reject(s, "convert_media", source=video, filename="../bad.mov")
        before = s.call("get_media")["edit"]
        for ext, codec in [("mp3", "mp3"), ("flac", "flac"), ("m4a", "aac")]:
            out = s.call("convert_media", source=audio, filename="audio."+ext)
            assert check(Path(out["path"]), 1) == [codec]
        result = json.loads(post(url+"convert", dict(source=video, filename="silent.webm")))
        assert check(Path(result["path"]), 10) == ["vp9"]
        reject(s, "convert_media", source=audio, filename="audio.mp3")
        assert s.call("get_media")["edit"] == before and s.call("get_media")["revision"] == 2
        for ext, expected in [("webm", ["vp9", "opus"]), ("m4a", ["aac"]),
                              ("mov", ["h264", "aac"]), ("mkv", ["h264", "aac"])]:
            out = s.call("export_edit", revision=2, filename=f"convert.{ext}")
            assert check(Path(out["path"])) == expected
        transitions(s, root, url, images, audio, temp)
        if stress:
            url = matrix(s, root, url, video, audio)
            full_length(s, images, audio)
        if wait:
            print(url, flush=True)
            import time
            for _ in range(420):
                if (root/"done").exists():
                    break
                time.sleep(1)
        assert s.call("close_studio")["closed"]
        assert not s.call("close_studio")["closed"]
        assert not list((root/"exports").glob(".*"))
        url = s.call("open_studio")["url"]
        s.call("create_project", project_name="new", parent_dir=temp)
        try:
            urlopen(url+"state", timeout=2)
            raise AssertionError("old project still accessible")
        except OSError:
            pass
        print("Media checks passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("binary")
    parser.add_argument("--demo", type=Path)
    parser.add_argument("--wait", action="store_true")
    parser.add_argument("--matrix", action="store_true", help="Check 48 mixes, concurrent saves and a 5-minute edit")
    parser.add_argument("--installed", action="store_true", help="Require the launcher's media dependency")
    options = parser.parse_args()
    if options.installed:
        os.environ.pop("STORYSEED_FFMPEG", None)
        os.environ.pop("STORYSEED_BIN", None)
    elif shutil.which("ffmpeg"):
        os.environ.setdefault("STORYSEED_FFMPEG", shutil.which("ffmpeg"))
    with tempfile.TemporaryDirectory() as temp:
        verify(options.binary, (options.demo or Path(temp)/"media").resolve(), options.wait, options.matrix)
