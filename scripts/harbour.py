"""Rebuild the local multi-shot example. Does not replace an existing edit."""
import argparse
import json
from pathlib import Path
import os
import runpy
import shutil
import subprocess

session = runpy.run_path(str(Path(__file__).with_name("test-plan-boundaries.py")))["session"]
examples = Path(__file__).resolve().parents[1] / "docs/examples"


def shore(s, cid):
    # A snow-covered bank in the foreground under both pairs of boots.
    vertices = [[614, 720], [706, 657], [829, 633], [754, 620], [692, 599],
                [797, 568], [925, 562], [1016, 544], [1193, 553], [1280, 532], [1280, 720]]
    s.call("draw", composition_id=cid, commands=[
        dict(type="fill_path", vertices=vertices, color="#A9BCCF"),
        dict(type="fill_path", vertices=[[x,y-12] for x,y in vertices[1:-1]]+
             [[1280,515],[1280,674],[1080,648],[948,653],[831,632],[762,609]], color="#D5E3EB"),
    ])


def stage(s, root, story):
    if root.exists():
        s.call("open_project", project_root=str(root))
    else:
        s.call("create_project", project_name=root.name, parent_dir=str(root.parent))
    media = s.call("get_media")
    assert not media["revision"], "use a new directory to avoid overwriting your edit"
    ids = {c["name"]: c["id"] for c in media["canvases"]}
    colors = json.loads((examples/"starter-edits.json").read_bytes())
    for shot in story["shots"]:
        name, starter = shot["name"], shot["starter"]
        if name not in ids:
            palette = dict(colors[starter]) if shot.get("palette") else {}
            if "overrides" in shot:
                overrides = shot["overrides"]
                palette.update(background=overrides["background"],
                               starter_colors={**palette["starter_colors"], **overrides["starter_colors"]})
            ids[name] = s.call("create_composition", name=name, starter=starter,
                               width=1280, height=720, **palette)["composition_id"]
            if starter == "landscape":
                shore(s,ids[name])
    s.call("set_voices", engine="qwen17", voices=story["voices"])
    s.call("save_project")
    for shot in story["shots"]:
        cid = ids[shot["name"]]
        plan = s.call("synthesize_dialogue", engine="qwen17", lead=.55, gap=.27, fps=24,
                      lines=[dict(line, polish=True) for line in shot["lines"]])
        print(shot["name"], plan["created"], plan["cues"], flush=True)
        actors = []
        for actor in shot["actors"]:
            child = actor["id"] == "violet"
            actions = [c["action"] for c in plan["cues"] if c["character"] == actor["id"]]
            # Listeners blink once partway through the other person's line.
            other = next((c["action"] for c in plan["cues"] if c["character"] != actor["id"]), None)
            if other:
                frame = (other["start"]+other["end"])//2
                actions.append(dict(kind="blink",start=frame,end=frame+4))
            actors.append(dict(actor, ground=85, color="#67459A" if child else "#087975",
                               mirror=not child, actions=actions))
        frames = plan["frames"]+10
        lights = [dict(cue, start=round(cue["start"]*frames), end=round(cue["end"]*frames))
                  for cue in shot.get("signals", [])]
        timeline = dict(actors=actors, fps=24, frames=frames, dialogue=plan["dialogue"],
                        camera=shot["camera"], lights=lights)
        s.call("set_timeline", composition_id=cid, timeline=timeline)
        s.call("save_project")
    return [ids[shot["name"]] for shot in story["shots"]]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("binary")
    parser.add_argument("directory", type=Path)
    parser.add_argument("--stage-only", action="store_true")
    args = parser.parse_args()
    if ffmpeg := shutil.which("ffmpeg"):
        os.environ.setdefault("STORYSEED_FFMPEG", ffmpeg)
    story = json.loads((examples/"harbour.json").read_bytes())
    with session(str(Path(args.binary).resolve())) as s:
        ids = stage(s, args.directory.resolve(), story)
        if args.stage_only:
            return
        media = s.call("get_media")
        tokens = {c["id"]: c["animation"] for c in media["canvases"]}
        shots = [dict(composition_id=i, animation=tokens[i]) for i in ids]
        result = s.call("assemble_dialogue", revision=0, shots=shots, crossfade=.4)
        movie = s.call("export_edit", revision=result["revision"], filename="harbour.mp4")
        print(movie)
        subprocess.run(["ffmpeg","-v","error","-xerror","-i",movie["path"],"-f","null","-"],check=True)


if __name__ == "__main__":
    main()
