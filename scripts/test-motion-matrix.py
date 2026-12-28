"""Exercise both directions of travel, different rigs and paired gestures through the MCP."""
import argparse
import base64
from datetime import datetime
from fractions import Fraction
import io
import itertools
import json
import math
from pathlib import Path
import random
import runpy
import subprocess
import tempfile
import time

from PIL import Image, ImageChops, ImageStat

session = runpy.run_path(str(Path(__file__).with_name("test-plan-boundaries.py")))["session"]
sizes = [(576,324), (320,320), (320,576), (640,480), (720,1280),
         (1280,720), (1080,1080), (1920,1080), (1080,1920), (854,480)]


def meeting(w, h, fps, mirrors, variant):
    # Both actor frames must fit even in portrait. Measure travel in local units.
    size = min(72, 40*w/h)
    side = size*h/w
    start = 8
    steps = (3, 4, 5)[variant]
    end = start + steps * max(4, math.ceil(.30*fps)) + 1
    touch = end + fps
    frames = touch + fps + 8
    actors = []
    for i, sign in enumerate((-1, 1)):
        scale = 1. if i == 0 else (1., .88, .94)[variant]
        to = 50 + sign * side * (.26 if variant else .28)
        distance = (.40, .43, .27)[variant] * side * scale
        x = to + sign * distance
        walk = dict(kind="walk", start=start, end=end, to=to)
        if variant != 1:
            walk["steps"] = steps
        actions = [
            dict(kind="turn", start=touch+fps//2, end=frames-1, facing="front"),
            dict(kind="grin", start=end, end=frames),
            dict(kind="turn", start=0, end=start, facing="right" if i == 0 else "left"),
            dict(kind="nod", start=end, end=end+fps//2),
            dict(kind="blink", start=end+1, end=end+3),
            walk,
            dict(kind="worried", start=0, end=end-1),
        ]
        actors.append(dict(id=str(i), mirror=bool(mirrors & (1 << i)), actions=actions,
                           color=("#026961", "#76398C")[i], hat=("#F04532", "#DA8113")[i],
                           height=size*scale, x=x, ground=86))
    cue = dict(actors=["1","0"], start=touch-fps//2, end=touch+fps//2)
    timeline = dict(actors=actors, frames=frames, fps=fps, high_fives=[cue])
    if variant:
        timeline["foley"] = dict(step=.5, clap=.62)
    if variant == 2:
        timeline["camera"] = {"from": 1., "to": 1.09, "anchor": [50,60]}
    return timeline, start, end, touch, steps


def sample(s, cid, frame):
    reply = s.rpc("tools/call", name="preview_frame", arguments=dict(composition_id=cid, frame=frame))
    assert not reply.get("isError"), reply
    info, image = reply["content"]
    return json.loads(info["text"])["anchors"], base64.b64decode(image["data"])


def check_movie(movie, size, fps, frames, previews, sounds):
    path = movie["path"]
    meta = json.loads(subprocess.check_output([
        "ffprobe", "-v", "error", "-show_streams", "-of", "json", path]))
    stream, *audio = meta["streams"]
    if sounds:
        assert len(audio) == 1 and audio[0]["codec_name"] == "aac"
        assert abs(float(audio[0]["duration"]) - frames/fps) < .025
        pcm = memoryview(subprocess.check_output([
            "ffmpeg", "-v", "error", "-xerror", "-i", path, "-vn", "-f", "s16le", "-"
        ])).cast("h")
        for frame in sounds:
            onset = math.ceil(frame * 48000 / fps)
            assert max(map(abs,pcm[onset-1920:onset-640])) < 80, frame
            assert max(map(abs,pcm[onset:onset+960])) > 500, frame
    else:
        assert not audio
    assert stream["codec_name"] == "h264" and (stream["width"], stream["height"]) == size
    assert int(stream["nb_frames"]) == frames and Fraction(stream["r_frame_rate"]) == fps
    assert abs(float(stream["duration"]) - frames/fps) < .0001
    order = sorted(previews)
    select = "+".join(f"eq(n\\,{i})" for i in order)
    data = subprocess.check_output(["ffmpeg", "-v", "error", "-xerror", "-i", path, "-vf",
                                    f"select={select}", "-fps_mode", "passthrough",
                                    "-f", "rawvideo", "-pix_fmt", "rgb24", "-"])
    length = size[0] * size[1] * 3
    assert len(data) == len(order)*length
    errors = []
    for j, i in enumerate(order):
        decoded = Image.frombytes("RGB",size,data[j*length:(j+1)*length])
        expected = Image.open(io.BytesIO(previews[i])).convert("RGB")
        diff = ImageChops.difference(decoded, expected).convert("L")
        errors.append(ImageStat.Stat(diff).mean[0])
    assert max(errors) < 5, errors
    return round(max(errors), 3)


def verify(binary, root, case):
    (w,h), fps, mirrors, variant = case
    timeline, first, end, touch, steps = meeting(w,h,fps,mirrors,variant)
    frames = timeline["frames"]
    with session(binary) as s:
        s.call("create_project", parent_dir=str(root.parent), project_name=root.name)
        cid = s.call("create_composition", name="meeting", width=w, height=h,
                     background="#DAE7F0")["composition_id"]
        s.call("set_timeline", composition_id=cid, timeline=timeline)
        s.call("save_project")
        contact, image = sample(s,cid,touch)
        hands = [contact[str(i)]["left_hand" if bool(mirrors & (1<<i)) != bool(i) else "right_hand"]
                 for i in range(2)]
        assert math.dist(*hands) < .003, hands
        for hand in hands:
            pixel = Image.open(io.BytesIO(image)).convert("RGB").getpixel(tuple(map(round,hand)))
            assert pixel == (235,171,125), pixel
    with session(binary) as s:
        s.call("open_project", project_root=str(root))
        assert sample(s,cid,touch) == (contact,image)
        previews = {touch:image}
        # Check on both sides of a non-integral beat and after the last step.
        beat = first + math.ceil((end-first)/steps)
        prev = None
        for f in [beat-1, beat, beat+1, end-1, end, frames-1]:
            anchors, previews[f] = sample(s,cid,f)
            for actor in timeline["actors"]:
                who = actor["id"]
                def world(point):
                    if "camera" not in timeline:
                        return point
                    t = f/(frames-1)
                    zoom = 1+.09*t*t*(3-2*t)
                    return [pivot+(v-pivot)/zoom for v,pivot in zip(point,[.5*w,.60*h])]
                pos = {key:world(point) for key,point in anchors[who].items()}
                if f in [beat,beat+1,end]:
                    y = (actor["ground"]-.0445*actor["height"])*h/100
                    assert any(abs(pos[key][1]-y)<.003 and math.dist(pos[key],prev[who][key])<.003
                               for key in ("left_foot","right_foot")), (f,who,pos)
                if f >= end:
                    x = next(a["to"] for a in actor["actions"] if a["kind"] == "walk")
                    assert abs(pos["pelvis"][0]-x*w/100)<.003
                anchors[who] = pos
            prev = anchors
        movie = s.call("export_video", composition_id=cid, filename="check.mp4")
        events = [first + math.ceil(k*(end-first)/steps) for k in range(1,steps+1)]
        error = check_movie(movie,(w,h),fps,frames,previews,events+[touch] if variant else [])
        assert list(Path(movie["path"]).parent.iterdir()) == [Path(movie["path"])]
    return dict(frames=frames, max_mae=error)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("binary", type=Path)
    parser.add_argument("--full", action="store_true")
    parser.add_argument("--until", type=datetime.fromisoformat, help="Local ISO stop time, between cases")
    parser.add_argument("--start", type=int, default=0)
    parser.add_argument("--count", type=int)
    args = parser.parse_args()
    cases = list(itertools.product(sizes,range(12,31),range(4),range(3)))
    random.Random(705).shuffle(cases)
    if not args.full:
        cases = [(sizes[i],fps,i,i%3) for i,fps in enumerate([24,12,29,30])]
    for index, case in enumerate(cases):
        if index < args.start:
            continue
        if args.count is not None and index >= args.start+args.count:
            break
        if args.until and datetime.now(args.until.tzinfo)>=args.until:
            break
        t = time.monotonic()
        with tempfile.TemporaryDirectory() as tmp:
            try:
                result = verify(str(args.binary.resolve()),Path(tmp)/"steps",case)
            except Exception:
                print("failed",index,case,flush=True)
                raise
        print(json.dumps(dict(index=index,case=case,seconds=round(time.monotonic()-t,2),**result)), flush=True)


if __name__ == "__main__":
    main()
