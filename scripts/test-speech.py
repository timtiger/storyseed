"""End-to-end voice, edit and animation test with real optional local weights."""
import argparse
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import tempfile
import time
import wave

session = runpy.run_path(str(Path(__file__).with_name("test-plan-boundaries.py")))["session"]


def run(binary, engine, root, change, directed=False):
    voices = {"qwen": {"violet": "vivian", "jade": "serena"},
              "qwen17": {"violet": "vivian", "jade": "serena"},
              "kokoro": {"violet": "3", "jade": "58"}}
    script = dict(engine=engine, voices=voices[engine], lead=0.35, gap=0.2, fps=24, lines=[
        dict(character="violet", text="你听，是谁在敲窗户？", gesture="surprise"),
        dict(character="jade", text="是小雨点！它想跟我们一起跳舞。", gesture="wave"),
        dict(character="violet", text="那就一起跳吧！", gesture="jump"),
    ])
    if directed:
        script["lines"][1]["text"] = "是小雨点！听，它在给我们打节拍呢。"
        directions = [
            "轻声问身边的朋友，带着好奇，句尾微微上扬。",
            "像和身边的小伙伴说悄悄话，先惊喜地认出小雨点，停一停，再用轻快、自然的口吻邀请对方仔细听。",
            "笑着欢呼，像是在邀请好朋友一起跳舞，轻快而自然。",
        ]
        for line, direction in zip(script["lines"], directions):
            line["polish"] = True
            if engine == "qwen17":
                line["style"] = direction
            elif engine == "kokoro":
                line["speed"] = 0.95
        if engine == "qwen":
            voices[engine].update(violet="serena", jade="vivian")
            script["lines"][1].update(seed=123, temperature=0.8)
    with session(binary) as s:
        s.call("create_project", project_name=root.name, parent_dir=str(root.parent))
        cid = s.call("create_composition", name="雨点来做客", starter="interior",
                     width=1280, height=720)["composition_id"]
        assert s.call("get_media")["speech"][engine]["configured"]
        for bad in [dict(voices={}), dict(gap=-1), dict(lines=script["lines"]*2), dict(fps=1)]:
            assert s.rpc("tools/call", name="synthesize_dialogue", arguments=dict(script, **bad))["isError"]
        s.call("set_voices", engine=engine, voices=script.pop("voices"))
        start = time.monotonic()
        plan = s.call("synthesize_dialogue", **script)
        print(engine, "speech", time.monotonic()-start, plan, flush=True)
        assert plan["created"] == 3
        assert s.call("get_media")["revision"] == 0
        timeline = json.loads((Path(__file__).resolve().parents[1]/"docs/examples/window-friends.json").read_text(encoding="utf8"))
        timeline.update(frames=plan["frames"], fps=plan["fps"], dialogue=plan["dialogue"])
        for actor in timeline["actors"]:
            actor["actions"] = [cue["action"] for cue in plan["cues"] if cue["character"] == actor["id"]]
        s.call("set_timeline", composition_id=cid, timeline=timeline)
        s.call("save_project")
        s.call("export_video", composition_id=cid, filename="scene.mp4")
        clips = [dict(source="exports/scene.mp4")]
        edit = dict(clips=clips, tracks=plan["tracks"], captions=plan["captions"])
        s.call("set_edit", revision=0, edit=edit)
    with session(binary) as s:
        s.call("open_project", project_root=str(root))
        media = s.call("get_media")
        assert media["cast"][engine] == voices[engine]
        assert sum("speech" in f for f in media["sources"]) == 3
        start = time.monotonic()
        cached = s.call("synthesize_dialogue", **script)
        print("cache", time.monotonic()-start, flush=True)
        assert cached["reused"] == 3 and cached["created"] == 0 and cached["tracks"] == plan["tracks"]
        assert cached["dialogue"] == plan["dialogue"]
        # One-off audition under a different actor ID must leave the cast intact.
        line = dict(script["lines"][0], character="jade")
        audition = s.call("synthesize_dialogue", engine=engine,
                          voices={"jade": voices[engine]["violet"]}, lines=[line])
        assert audition["reused"] == 1 and audition["tracks"][0]["source"] == plan["tracks"][0]["source"]
        assert s.call("get_media")["cast"][engine] == voices[engine]
        files = {a["asset_id"]:root/a["stored_relative_path"] for a in json.loads(
            (root/"project.storyseed").read_text(encoding="utf8"))["assets"]}
        for cue, track, caption in zip(plan["cues"], plan["tracks"], plan["captions"]):
            with wave.open(str(files[cue["source"]])) as wav:
                seconds = wav.getnframes()/wav.getframerate()
            assert abs(seconds-(caption["end"]-caption["start"])) < 0.0001
            assert track["delay"] == caption["start"]
            assert abs(cue["action"]["start"]/24-track["delay"]) <= 1/48
        if change:
            script["lines"][1]["text"] = "是会跳舞的小雨点！"
            updated = s.call("synthesize_dialogue", **script)
            assert updated["created"] == 1 and updated["reused"] == 2
            assert s.call("get_media")["revision"] == 1
        result = s.call("export_edit", revision=1, filename="rain.mp4")
        print(result, flush=True)
        subprocess.run(["ffmpeg","-v","error","-xerror","-i",result["path"],"-f","null","-"],check=True)
        assert abs(result["seconds"]-plan["frames"]/24) <= 0.025
        print("PASS: dialogue, animation, captions, reload, cache and decode")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("binary")
    parser.add_argument("--engine", choices=["kokoro","qwen","qwen17"], default="kokoro")
    parser.add_argument("--directed", action="store_true", help="Run the revised rain script with per-line voice settings")
    parser.add_argument("--demo", type=Path)
    parser.add_argument("--change", action="store_true")
    args = parser.parse_args()
    # The development binary has no launcher to supply the test decoder path.
    if ffmpeg := shutil.which("ffmpeg"):
        os.environ.setdefault("STORYSEED_FFMPEG", ffmpeg)
    with tempfile.TemporaryDirectory() as tmp:
        run(str(Path(args.binary).resolve()),args.engine,(args.demo or Path(tmp)/"voices").resolve(),args.change,args.directed)
