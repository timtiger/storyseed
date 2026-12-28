"""Create an editable six-shot StorySeed performance with local Qwen 1.7B dialogue."""
import argparse
import base64
import json
import os
from pathlib import Path
import random
import runpy
import shutil
import subprocess
import tempfile

session = runpy.run_path(str(Path(__file__).with_name("test-plan-boundaries.py")))["session"]
example = Path(__file__).resolve().parents[1] / "docs/examples/summit.json"


def mountains(s, cid, scene):
    # Three mountain planes and a snow shelf, lit from the valley to the east.
    rng = random.Random(102+scene)
    commands = []

    def path(color, vertices, opacity=1):
        # Clip trees and mountain slopes that continue beyond the stage.
        for edge, sign in [(0,1),(1280,-1)]:
            clipped = []
            for (x,y),(u,v) in zip(vertices,vertices[1:]+vertices[:1]):
                inside = sign*(x-edge)>=0
                if inside:
                    clipped.append((x,y))
                if inside != (sign*(u-edge)>=0):
                    clipped.append((edge,y+(v-y)*(edge-x)/(u-x)))
            vertices = clipped
        if len(vertices)<3:
            return
        commands.append(dict(type="smooth_fill", color=color, vertices=vertices, opacity=opacity))

    def oval(color, x, y, rx, ry, opacity=1):
        commands.append(dict(type="ellipse", cx=x, cy=y, rx=rx, ry=ry, fill=color, opacity=opacity))

    def layer(name):
        commands.append(dict(type="layer_create", name=name))

    top = ["#273765", "#36457F", "#5B689E", "#8179AA", "#A77799", "#7E8EBD"][scene]
    horizon = ["#F2A39D", "#FFAE91", "#FFB389", "#FFC386", "#FFDB8F", "#FFE1A2"][scene]
    for i in range(80):
        t = (i/79)**.9
        color = "#" + "".join(f"{round(int(top[k:k+2],16)*(1-t)+int(horizon[k:k+2],16)*t):02x}"
                              for k in (1,3,5))
        commands.append(dict(type="rect",x=0,y=5*i,width=1280,height=6,fill=color))
    for _ in range([46,31,24,12,0,0][scene]):
        r = rng.uniform(.8,2.3)
        oval("#FFF0CD",rng.randrange(1280),rng.randrange(188),r,r,rng.uniform(.35,.93))
    if scene < 2:
        x = (231, 157)[scene]
        oval("#FFE4CA", x, 88, 25, 25, .98)
        oval("#515384", x+10, 81, 23, 23)
    else:
        sx, sy = [(750,410),(730,337),(628,115),(657,90)][scene-2]
        for r in range(6,0,-1):
            size = 68 + 23*r
            oval("#FFBD59",sx,sy,size,size,.096)
        oval("#FFF5C8",sx,sy,69,69)
    for x,y,span in [(125,157,143),(1058,219,187),(595,117,91),(449,241,154),(837,188,130)]:
        x += rng.randrange(-60,50)
        path("#FFE2CD",[(x-span,y),(x-22,y-6),(x+13,y-16),(x+46,y-8),(x+span,y-5)],.48)
        oval("#FFF5D2",x+30,y+7,span*.47,1.6,.63)

    layer("晨光 · 远峰")
    path("#B78799",[(0,302),(172,260),(376,344),(509,263),(640,328),(801,244),
                    (950,295),(1060,227),(1280,319),(1280,524),(0,524)])
    for x,y,wide in [(-80,174,450),(288,222,380),(536,320,283),(945,193,440),(1250,147,415)]:
        x += [0,-80,-53,97,12,-149][scene]
        r = wide
        path("#7C7499",[(x-r,499),(x-.42*r,y+88),(x-.29*r,y+93),(x,y),
                        (x+.23*r,y+67),(x+.34*r,y+72),(x+r,499)])
        path("#585F88",[(x,y),(x+.23*r,y+67),(x+.34*r,y+72),(x+r,499),
                        (x+.36*r,499),(x+.09*r,y+98)])
        path("#FFD5BB",[(x-.25*r,y+80),(x,y),(x+.23*r,y+67),(x+.34*r,y+72),
                        (x+.49*r,y+111),(x+.22*r,y+93),(x+.15*r,y+112),
                        (x-.03*r,y+53),(x-.12*r,y+72),(x-.10*r,y+48)])
        path("#FFEEE0",[(x-.26*r,y+84),(x,y),(x-.08*r,y+51),(x-.06*r,y+39)],
             .88)
    path("#555B85",[(0,331),(150,358),(293,412),(381,392),(520,431),(636,425),
                    (750,457),(976,367),(1100,391),(1280,314),(1280,541),(0,541)])
    layer("松林")
    def pine(x,y,height,green,snow):
        width = height*.255
        path("#343752",[(x-height*.028,y),(x,y-height),(x+height*.028,y)])
        for i in range(3):
            w = width*(1.-i*.19)
            bottom = y-height*(.12+i*.22)
            tip = bottom-.44*height
            path(green,[(x-w,bottom),(x,tip),(x+w,bottom),(x+.23*w,bottom-.026*height),
                         (x,bottom+.018*height)])
            path(snow,[(x-.73*w,bottom-.11*height),(x,tip),(x+.60*w,bottom-.16*height),
                       (x+.21*w,bottom-.19*height),(x-.13*w,bottom-.13*height),
                       (x-.28*w,bottom-.19*height)])
    for x in range(-20,1330,48):
        pine(x,545-abs(x-640)*.108,rng.randrange(51,137),"#424E70","#ABABCE")
    path("#B1BADB",[(0,453),(141,466),(347,522),(649,489),(850,497),(1100,459),
                    (1280,465),(1280,720),(0,720)])
    for x,y,height in [[30,536,353],[134,511,199],[1110,482,155],[1240,505,311]]:
        pine(x+rng.randrange(-40,26),y,height+rng.randrange(-60,60),"#273D5E","#DAE3FC")
    layer("脚下的雪")
    snow = "#DBE1F5" if scene<4 else "#FFEAD8"
    path(snow,[(0,497),(129,509),(361,545),(707,551),(969,499),(1216,481),
               (1280,484),(1280,720),(0,720)])
    path("#FFF5EB",[(0,491),(134,500),(365,539),(710,545),(989,489),(1280,466),
                    (1280,488),(989,503),(716,555),(359,547),(140,514),(0,512)])
    path("#B2BDDE",[(0,628),(380,683),(800,667),(1280,593),(1280,720),(0,720)],.60)
    for _ in range(48):
        x, y = rng.randrange(1280), rng.randrange(558,720)
        oval("#869AC5" if rng.random()<.5 else "#FFF9E3",x,y,rng.randrange(3,20),2,.54)
    for i in range(0,len(commands),64):
        s.call("draw",composition_id=cid,commands=commands[i:i+64])


def perform(scene, plan):
    # Each shot has a pickup, two lines and time for the listener to respond.
    b = round(plan["dialogue"][1]["delay"]*24)
    end = plan["frames"]
    frames = end + [12,10,14,12,38,42][scene]
    small, big = [(51,61),(66,76),(67,76),(53,63),(57,65),(64,74)][scene]
    x, y = [(19,48),(30,68),(35,63),(21,49),(31,69),(38,59)][scene]
    zoom = [(1,1.06),(1,1.09),(1.09,1.02),(1.03,1),(1.09,1),(1.07,1)][scene]
    bean = dict(id="bean", x=x, height=small, ground=80, color="#72428D",
                skin="#F9BE93", hat="#D84946", facing="right", actions=[])
    pine = dict(id="pine", x=y, height=big, ground=80, color="#157973",
                skin="#F3B184", hat="#E28B29", facing="right" if scene in (0,3) else "left",
                mirror=True, actions=[])
    timeline = dict(fps=24, frames=frames, dialogue=plan["dialogue"], actors=[bean,pine],
                    camera={"from":zoom[0],"to":zoom[1],"anchor":[50,55]},
                    foley=dict(step=.36,landing=.50,clap=.38))

    def act(who, kind, start, stop, **options):
        who["actions"].append(dict(kind=kind,start=start,end=stop,**options))

    if scene == 0:
        act(pine,"walk",0,36,to=67,steps=4)
        act(pine,"turn",36,49,facing="left")
        act(pine,"wave",50,max(75,b-3),cycles=1)
        act(pine,"grin",6,b)
        act(pine,"blink",b+7,b+10)
        act(bean,"walk",6,69,to=34,steps=6)
        act(bean,"worried",60,end)
        act(bean,"nod",b+6,b+24)
        act(bean,"blink",end-32,end-28)
        act(pine,"nod",end-26,end-10)
    elif scene == 1:
        act(pine,"walk",3,37,to=57,steps=3)
        act(pine,"worried",10,end-10)
        act(pine,"blink",b+12,b+16)
        act(bean,"worried",0,end)
        act(bean,"nod",b-5,b+30)
        act(bean,"blink",b+18,b+22)
        act(bean,"nod",end-39,end-12)
        act(pine,"nod",end-17,end+2)
    elif scene == 2:
        act(pine,"grin",5,end)
        act(pine,"wave",15,47,cycles=1)
        act(pine,"nod",b-33,b-12)
        act(pine,"blink",b+13,b+17)
        act(bean,"blink",31,35)
        act(bean,"surprise",b-3,b+17)
        act(bean,"grin",b+15,end+9)
        act(bean,"jump",end-35,end-9)
        act(bean,"turn",end-7,end+5,facing="front")
    elif scene == 3:
        # Three landings under the spoken count. The bigger sister waits, then follows.
        act(bean,"walk",4,b-9,to=31,steps=3)
        act(bean,"grin",4,end)
        act(pine,"walk",15,b+4,to=59,steps=3)
        act(pine,"turn",b+4,b+20,facing="left")
        act(pine,"worried",b,b+31)
        act(pine,"grin",b+32,end)
        act(pine,"blink",b+28,b+32)
        act(bean,"nod",end-30,end-13)
        act(bean,"blink",end-15,end-12)
    elif scene == 4:
        act(bean,"surprise",11,39)
        act(bean,"grin",40,frames-6)
        act(pine,"turn",19,34,facing="front")
        act(pine,"grin",40,frames-6)
        act(bean,"walk",b-24,b+10,to=40,steps=3)
        act(pine,"turn",b-23,b-10,facing="left")
        act(pine,"walk",b-7,b+24,to=59,steps=3)
        act(pine,"nod",b+25,b+38)
        act(bean,"blink",b+24,b+27)
        timeline["high_fives"] = [dict(actors=["bean","pine"],start=end-13,end=end+25)]
        timeline["lights"] = [dict(at=[49.06,15.97],radius=33,start=3,end=frames,fade=36)]
    else:
        act(bean,"nod",16,35)
        act(bean,"grin",23,end)
        act(bean,"blink",b+11,b+15)
        act(pine,"blink",34,38)
        act(pine,"grin",b-18,end+8)
        act(pine,"nod",b-5,b+14)
        act(bean,"turn",end-26,end-12,facing="left")
        act(bean,"walk",end-10,end+34,to=23,steps=4)
        act(pine,"walk",end,end+38,to=44,steps=4)
    return timeline


def stage(s, story, root, all_takes=False):
    preview = None
    if root.exists():
        s.call("open_project",project_root=str(root))
        state = s.call("get_media")
        if state["revision"] or state["canvases"]:
            raise ValueError("Choose a new project or an empty project containing only cached voices")
    else:
        s.call("create_project",project_name=root.name,parent_dir=str(root.parent))
    s.call("set_voices",engine="qwen17",voices=story["voices"])
    for i,shot in enumerate(story["shots"]):
        cid = s.call("create_composition",name=shot["name"],width=1280,height=720)["composition_id"]
        mountains(s,cid,i)
        if all_takes:
            for line in shot["lines"]:
                versions = [dict(line, seed=seed, polish=True) for seed in (42, 43, 44)]
                s.call("synthesize_dialogue", engine="qwen17", lines=versions, alternatives=True)
        plan = s.call("synthesize_dialogue",engine="qwen17",lead=.55,gap=.28,fps=24,
                      lines=[dict(line,polish=True) for line in shot["lines"]])
        timeline = perform(i,plan)
        s.call("set_timeline",composition_id=cid,timeline=timeline)
        s.call("save_project")
        print(cid,shot["name"],timeline["frames"],timeline["dialogue"],flush=True)
        if i == 4:
            cue = timeline["high_fives"][0]
            frame = (cue["start"]+cue["end"])//2
            result = s.rpc("tools/call",name="preview_frame",arguments=dict(composition_id=cid,frame=frame))
            image = next(c["data"] for c in result["content"] if c["type"]=="image")
            preview = base64.b64decode(image)
    return preview


def selected_takes(manifest, choices):
    """Resolve the listening sheet against the original, unmodified summit cut."""
    rows = choices.get("selected")
    if choices.get("title") != "最小的脚步" or not isinstance(rows, list) or not 1 <= len(rows) <= 12:
        raise ValueError("Expected a summit sheet with 1–12 choices")
    audio = {a["asset_id"]: a["speech"] for a in manifest["assets"] if a.get("speech")}
    edit = manifest["edit"]["edit"]
    jobs = {}
    for row in rows:
        number = row["line"]
        if type(number) is not int or not 1 <= number <= 12 or number in jobs:
            raise ValueError("Line must be unique and in 1–12")
        shot, line = divmod(number - 1, 2)
        page = manifest["compositions"][shot]
        cue = page["timeline"]["dialogue"][line]
        old = cue["source"]
        new = row["source"]
        if (page["composition_id"] != edit["clips"][shot]["shot"]
                or row["shot"] != shot + 1 or row["character"] != cue["character"]
                or old != row["original"] or old != edit["tracks"][number - 1]["source"]
                or new not in audio or row["text"] != audio[old]["text"]
                or row["seed"] != audio[new].get("seed", 42)
                or any(audio[new].get(k) != audio[old].get(k) for k in ("text", "engine", "voice"))):
            raise ValueError(f"Line {number} does not match the project. Check the original and take.")
        jobs[number] = (page["composition_id"], line, cue["character"], old, new)
    return [jobs[k] for k in sorted(jobs)]


def copy_project(source, dest, manifest):
    """Copy only the local assets and linked renders into a new directory."""
    dest.mkdir()
    (dest / "project.storyseed").write_text(json.dumps(manifest, ensure_ascii=False), encoding="utf-8")
    for folder, files in [
        ("assets", [a["stored_relative_path"] for a in manifest["assets"]]),
        ("exports", [c["source"] for c in manifest["edit"]["edit"]["clips"]]),
    ]:
        (dest / folder).mkdir()
        for name in set(files):
            path = Path(name)
            if (path.parent != Path(folder) or not path.name or ":" in path.name
                    or (source / path).resolve().parent != source / folder):
                raise ValueError("Expected a local project file")
            shutil.copyfile(source / path, dest / path)


def apply_sheet(binary, source, choices, output):
    if output.exists() or output.is_relative_to(source):
        raise ValueError("Use a new output directory outside the original project")
    manifest = json.loads((source / "project.storyseed").read_bytes())
    jobs = selected_takes(manifest, json.loads(choices.read_bytes()))
    with tempfile.TemporaryDirectory(dir=output.parent) as tmp:
        project = Path(tmp) / output.name
        copy_project(source, project, manifest)
        with session(binary) as s:
            s.call("open_project", project_root=str(project))
            for cid, line, character, old, new in jobs:
                if old == new:
                    continue
                state = s.call("get_media")
                page = next(p for p in state["canvases"] if p["id"] == cid)
                s.call("replace_dialogue", revision=state["revision"], composition_id=cid,
                       animation=page["animation"], line=line, character=character, source=new)
                print(cid, character, old, "->", new, flush=True)
            revision = s.call("get_media")["revision"]
            s.call("export_edit", revision=revision, filename="summit.mp4")
        if output.exists():
            raise FileExistsError(output)
        project.rename(output)
    print(output / "exports/summit.mp4")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("binary",type=Path)
    parser.add_argument("directory",type=Path)
    parser.add_argument("--all-takes", action="store_true", help="Prepare three takes per line for blind listening")
    parser.add_argument("--source", type=Path, help="Original summit project containing all takes")
    parser.add_argument("--choices", type=Path, help="Apply an offline listening sheet to a new copy")
    args = parser.parse_args()
    if bool(args.source) != bool(args.choices):
        parser.error("Use --source and --choices together")
    if args.choices and args.all_takes:
        parser.error("Choose either new recordings or a listening sheet")
    if ffmpeg := shutil.which("ffmpeg"):
        os.environ.setdefault("STORYSEED_FFMPEG",ffmpeg)
    if args.choices:
        apply_sheet(str(args.binary.resolve()), args.source.resolve(), args.choices, args.directory.resolve())
        return
    with session(str(args.binary.resolve())) as s:
        preview = stage(s,json.loads(example.read_bytes()),args.directory.resolve(),args.all_takes)
        shots = [dict(composition_id=c["id"],animation=c["animation"])
                 for c in s.call("get_media")["canvases"]]
        result = s.call("assemble_dialogue",revision=0,shots=shots,crossfade=.3)
        movie = s.call("export_edit",revision=result["revision"],filename="summit.mp4")
        print(movie,flush=True)
        if preview:
            with Path(movie["path"]).with_name("summit.png").open("xb") as file:
                file.write(preview)
        # Packaged launchers set the processor path only in their child process.
        if processor := os.environ.get("STORYSEED_FFMPEG"):
            subprocess.run([processor,"-v","error","-xerror","-i",movie["path"],
                            "-f","null","-"],check=True)


if __name__ == "__main__":
    main()
