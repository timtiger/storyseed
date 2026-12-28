"""Offline end-to-end regression for multi-shot dubbing via MCP and Studio."""
import argparse
from copy import deepcopy
from pathlib import Path
import json
import runpy
import subprocess
import tempfile
import wave

dub = runpy.run_path(str(Path(__file__).with_name("test-dubbing.py")))


def with_readings(root):
    """Use three cached takes for one sentence, with no installed model."""
    manifest = root/"project.storyseed"
    data = json.loads(manifest.read_bytes())
    for i in range(3):
        wav = deepcopy(data["assets"][i])
        name = f"take-{i}.wav"
        dest = root/"assets"/name
        dest.write_bytes((root/wav["stored_relative_path"]).read_bytes())
        if i == 1:
            with wave.open(str(dest),"wb") as out:
                out.setparams((1,2,8000,0,"NONE",""))
                for ms,amp in [(90,0),(110,5000),(950,0),(850,20000)]:
                    out.writeframes(amp.to_bytes(2,"little")*(ms*8))
        speech = dict(engine="qwen17", voice="vivian", text="甲")
        if i:
            speech["seed"] = 42+i
        wav.update(asset_id=f"ast_00{i+4}", stored_relative_path="assets/"+name,
                   speech=speech, original_filename=name)
        data["assets"].append(wav)
    manifest.write_text(json.dumps(data),encoding="utf8")
    return root


def prepare(s, root):
    s.call("open_project", project_root=str(root))
    ids = [s.call("get_media")["canvases"][0]["id"]]
    for name in ["相遇", "告别"]:
        ids.append(s.call("create_composition", name=name, width=576, height=324)["composition_id"])
    for i, (cid, fps) in enumerate(zip(ids, (23, 24, 29))):
        plan = s.call("synthesize_dialogue", engine="kokoro", voices={"a":"3"},
                      lead=.55, gap=.22, fps=fps, lines=[
                          dict(character="a", text="乙" if i==1 else "甲", gesture="wave"),
                          dict(character="a", text="甲", gesture="blink")])
        assert plan["reused"] == 2
        actor = dict(id="a", x=50, height=68, ground=85, actions=[c["action"] for c in plan["cues"]])
        timeline = dict(fps=fps, frames=plan["frames"]+10, dialogue=plan["dialogue"], actors=[actor])
        s.call("set_timeline", composition_id=cid, timeline=timeline)
    s.call("save_project")
    return ids


def verify(binary, parent):
    root = with_readings(dub["fixture"](binary, parent))
    manifest = root/"project.storyseed"
    with dub["session"](binary) as s:
        ids = prepare(s, root)
        versions = s.call("synthesize_dialogue",engine="qwen17",voices={"a":"vivian"},
                          alternatives=True,lines=[dict(character="a",text="甲",seed=i) for i in (44,42,43)])
        assert versions["created"] == 0 and versions["reused"] == 3 and "frames" not in versions
        assert [t["seconds"] for t in versions["takes"]] == [3,1,2]
        assert [t["opening_gap_ms"] for t in versions["takes"]] == [None,None,950]
        url = s.call("open_studio")["url"]
        state = s.call("get_media")
        shots = [dict(composition_id=c["id"], animation=c["animation"]) for c in state["canvases"]]

        def reject(name, **args):
            before = manifest.read_bytes(), set((root/"exports").iterdir())
            assert s.rpc("tools/call", name=name, arguments=args)["isError"], args
            assert before == (manifest.read_bytes(), set((root/"exports").iterdir()))

        for bad in (dict(revision=9), dict(shots=[]), dict(shots=shots[:1]*2),
                    dict(shots=[dict(shots[0], animation="bad")]), dict(crossfade=1.9)):
            reject("assemble_dialogue", **dict(dict(revision=0,shots=shots),**bad))
        res = dub["post"](url, "assemble", revision=0, shots=shots, crossfade=.35)
        assert res == dict(shots=3,lines=6,revision=1)
        reject("assemble_dialogue", revision=1, shots=shots)
        edit = s.call("get_media")["edit"]
        assert len(edit["tracks"]) == len(edit["captions"]) == 6
        edit["tracks"][2]["volume"] = .65
        edit["tracks"].append(dict(edit["tracks"][0], delay=.05, volume=.12))
        edit["captions"][4]["text"] = "手改字幕"
        edit["size"] = [576,324]
        for key, change in (("tracks",dict(delay=1)),("captions",dict(start=1)),("clips",dict(start=.5))):
            broken = deepcopy(edit)
            broken[key][0].update(change)
            reject("set_edit", revision=1, edit=broken)
        s.call("set_edit", revision=1, edit=edit)
        edit = s.call("get_media")["edit"]
        reject("arrange_dialogue", revision=2, order=ids[0:1]*3)
        reject("arrange_dialogue", revision=2, order=ids, crossfade=2)
        candidate = s.call("arrange_dialogue", revision=2, order=ids[::-1], crossfade=.4)
        assert candidate["edit"]["captions"][0]["text"] == "手改字幕"
        assert candidate["edit"]["tracks"][-1] == edit["tracks"][-1]
        assert s.call("get_media")["edit"] == edit
        back = dub["post"](url, "arrange", **candidate, order=ids, crossfade=.35)
        assert [c["shot"] for c in back["edit"]["clips"]] == ids
        assert [t["source"] for t in back["edit"]["tracks"]] == [t["source"] for t in edit["tracks"]]
        assert all(abs(a["start"]-b["start"]) < 1e-6 for a,b in zip(back["edit"]["captions"],edit["captions"]))
        rec = next(f["source"] for f in state["sources"] if f.get("speech",{}).get("text")=="丙")
        req = dict(revision=2, composition_id=ids[1], animation=shots[1]["animation"],
                   character="a", line=0, source=rec)
        reject("replace_dialogue", **dict(req, composition_id=ids[2], animation=shots[2]["animation"]))
        saved = s.call("replace_dialogue", **req)
        assert saved["revision"] == 3
        reject("replace_dialogue", **req)
    with dub["session"](binary) as s:
        s.call("open_project", project_root=str(root))
        state = s.call("get_media")
        updated = state["edit"]
        assert updated["clips"][0::2] == edit["clips"][0::2]
        assert updated["clips"][1]["source"] == saved["clip"] != edit["clips"][1]["source"]
        assert updated["tracks"][2]["volume"] == .65
        assert updated["tracks"][-1] == edit["tracks"][-1]
        assert updated["captions"][4]["text"] == "手改字幕"
        for i, cue in enumerate(updated["captions"]):
            assert abs(cue["start"] - edit["captions"][i]["start"] - int(i>2)) < 1e-6
            assert cue["start"] == updated["tracks"][i]["delay"]
        timeline = json.loads(manifest.read_bytes())["compositions"][1]["timeline"]
        assert timeline["dialogue"][0]["source"] == rec
        assert timeline["frames"] == next(c["frames"] for c in state["canvases"] if c["id"]==ids[1])
        result = s.call("export_edit", revision=3, filename="complete.mp4")
        assert result["frames"] > 200
        print("PASS: 23/24/29 fps, 6 lines, transitions, reorder, extra track, retime, conflicts and reopen")


def capacity(binary, parent):
    root = dub["fixture"](binary, parent)
    with dub["session"](binary) as s:
        s.call("open_project", project_root=str(root))
        for i in range(11):
            s.call("create_composition", name=f"片段 {i}", width=576, height=324)
        ids = [c["id"] for c in s.call("get_media")["canvases"]]
        for i,cid in enumerate(ids):
            fps = (23,24,25,29)[i%4]
            timeline = dict(fps=fps,frames=3*fps+1,actors=[dict(id="a",x=50,height=60,ground=90)],
                            dialogue=[dict(character="a",source="ast_001",delay=t) for t in (.35,1.6)])
            s.call("set_timeline", composition_id=cid, timeline=timeline)
        pages = s.call("get_media")["canvases"]
        shots = [dict(composition_id=c["id"], animation=c["animation"]) for c in pages]
        result = s.call("assemble_dialogue", revision=0, shots=shots, crossfade=.4)
        assert result["lines"] == 24
        edit = s.call("get_media")["edit"]
        edit["size"] = [576,324]
        edit["tracks"] += [dict(source="ast_002",delay=i*3) for i in range(4)]
        s.call("set_edit",revision=1,edit=edit)
        assert s.rpc("tools/call",name="set_edit",arguments=dict(
            revision=2,edit=dict(edit,tracks=edit["tracks"]+[edit["tracks"][0]])))["isError"]
        saved = s.call("export_edit",revision=2,filename="capacity.mp4")
        expected = round(sum(c["end"] for c in edit["clips"])*30)-11*12
        assert saved["frames"] == expected
        print("PASS: 12 linked shots, 24 cues, 28 tracks,",expected,"frames")


def retake(binary, parent):
    """Change only the performance. Preserve exact audio cuts and manual edits."""
    root = with_readings(dub["fixture"](binary, parent))
    # Archive tools often omit empty directories. A voice-only copy can still be edited.
    (root/"exports").rmdir()
    manifest = root/"project.storyseed"
    with dub["session"](binary) as s:
        ids = prepare(s,root)
        state = s.call("get_media")
        shots = [dict(composition_id=c["id"], animation=c["animation"]) for c in state["canvases"]]
        s.call("assemble_dialogue", revision=0, shots=shots, crossfade=.3)
        edit = s.call("get_media")["edit"]
        edit["captions"][2]["text"] = "手改字幕"
        edit["tracks"][2]["volume"] = .38
        s.call("set_edit", revision=1,edit=edit)
        target = dict(revision=2,**shots[1])
        timeline = s.call("get_composition_info",composition_id=ids[1])["timeline"]
        timeline["actors"][0]["actions"] = [dict(kind="walk",start=0,end=40,to=65)]
        timeline["foley"] = dict(step=.32)
        request = dict(**target,timeline=timeline)
        before = (manifest.read_bytes(),set((root/"exports").iterdir()))
        sample = s.rpc("tools/call",name="preview_frame",arguments=dict(
            composition_id=ids[1],timeline=timeline,frame=40))
        assert abs(json.loads(sample["content"][0]["text"])["anchors"]["a"]["pelvis"][0]-576*.65)<.01
        assert s.call("get_composition_info",composition_id=ids[1])["timeline"]["actors"][0]["actions"] != timeline["actors"][0]["actions"]
        for patch in [dict(frames=timeline["frames"]+1),dict(fps=25),dict(dialogue=[]),
                      dict(actors=[]),dict(foley=dict(step=2))]:
            bad = dict(request,timeline=dict(timeline,**patch))
            assert s.rpc("tools/call",name="retake_shot",arguments=bad).get("isError"), patch
        assert before == (manifest.read_bytes(),set((root/"exports").iterdir()))
        result = s.call("retake_shot",**request)
        assert result["revision"] == 3
        for stale in [request,dict(request,revision=3)]:
            assert s.rpc("tools/call",name="retake_shot",arguments=stale).get("isError")
    with dub["session"](binary) as s:
        s.call("open_project",project_root=str(root))
        saved = s.call("get_media")["edit"]
        assert saved["clips"][1]["source"] != edit["clips"][1]["source"]
        edit["clips"][1]["source"] = result["clip"]
        assert saved == edit
        assert s.call("get_composition_info",composition_id=ids[1])["timeline"]["actors"][0]["actions"][0]["to"] == 65
        assert s.call("export_edit",revision=3,filename="revised.mp4")["frames"]>0
        print("PASS: retake one shot, unchanged cuts, subtitles, volumes and other clips")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("binary")
    parser.add_argument("--studio", action="store_true", help="Also test the UI with Node and jsdom")
    parser.add_argument("--capacity", action="store_true", help="Also render a full 12-shot edit")
    args = parser.parse_args()
    binary = str(Path(args.binary).resolve())
    with tempfile.TemporaryDirectory() as tmp:
        retake(binary,Path(tmp))
    with tempfile.TemporaryDirectory() as tmp:
        verify(binary, Path(tmp))
    if args.capacity:
        with tempfile.TemporaryDirectory() as tmp:
            capacity(binary, Path(tmp))
    if args.studio:
        with tempfile.TemporaryDirectory() as tmp, dub["session"](binary) as s:
            first = prepare(s, with_readings(dub["fixture"](binary, Path(tmp))))[0]
            timeline = s.call("get_composition_info", composition_id=first)["timeline"]
            timeline["actors"][0]["x"] = 40
            timeline["actors"].append(dict(id="b", x=60, height=68, ground=85))
            s.call("set_timeline", composition_id=first, timeline=timeline)
            local = Path(tmp)/"studio-url"
            local.write_text(s.call("open_studio")["url"], encoding="utf8")
            subprocess.run(["node", str(Path(__file__).with_name("test-sequence-studio.cjs")), str(local)], check=True)
