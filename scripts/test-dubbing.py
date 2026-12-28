"""Exercise Studio and MCP line replacement with cached PCM takes, no models."""
import argparse
import json
from pathlib import Path
import runpy
import tempfile
from urllib.request import Request, urlopen
import wave


session = runpy.run_path(str(Path(__file__).with_name("test-plan-boundaries.py")))["session"]


def post(url, route, **args):
    req = Request(url + route, json.dumps(args).encode(), {"Content-Type": "application/json"})
    with urlopen(req, timeout=90) as response:
        return json.load(response)


def fixture(binary, parent):
    root = parent / "dialogue"
    with session(binary) as s:
        s.call("create_project", parent_dir=str(parent), project_name=root.name)
        s.call("create_composition", name="shot", width=576, height=324)
        for i in (1, 2, 3):
            path = parent / f"line-{i}.wav"
            with wave.open(str(path), "wb") as wav:
                wav.setparams((1, 2, 8000, 0, "NONE", ""))
                wav.writeframes(bytes(16000 * i))
            s.call("import_asset", path=str(path))
        s.call("save_project")
    # Attach fixture metadata using the same schema as an existing voice project.
    manifest = root / "project.storyseed"
    data = json.loads(manifest.read_text(encoding="utf8"))
    for asset, text in zip(data["assets"], ["甲", "乙", "丙"]):
        asset["speech"] = dict(engine="kokoro", voice="3", text=text)
    manifest.write_text(json.dumps(data), encoding="utf8")
    return root


def verify(binary, parent):
    root = fixture(binary, parent)
    with session(binary) as s:
        s.call("open_project", project_root=str(root))
        url = s.call("open_studio")["url"]
        page = s.call("get_media")["canvases"][0]["id"]
        plan = post(url, "audition", engine="kokoro", voices={"a": "3"}, lines=[
            dict(character="a", text="甲"), dict(character="a", text="乙", gesture="wave"),
            dict(character="a", text="甲", gesture="blink")])
        assert plan["reused"] == 3
        actor = dict(id="a", x=50, height=70, ground=90,
                     actions=[cue["action"] for cue in plan["cues"] if cue["action"]])
        timeline = dict(fps=24, frames=plan["frames"], actors=[actor], dialogue=plan["dialogue"])
        s.call("set_timeline", composition_id=page, timeline=timeline)
        s.call("export_video", composition_id=page, filename="original.mp4")
        edit = dict(clips=[dict(source="exports/original.mp4")], captions=plan["captions"],
                    tracks=plan["tracks"])
        edit["tracks"][1]["volume"] = .65
        s.call("set_edit", revision=0, edit=edit)
        state = s.call("get_media")
        token = state["canvases"][0]["animation"]
        take = next(f for f in state["sources"] if f.get("speech", {}).get("text") == "丙")
        req = dict(composition_id=page, animation=token, line=1, character="a",
                   revision=1, source=take["source"])
        for bad in (dict(revision=0), dict(animation="old"), dict(line=9),
                    dict(character="other"), dict(source="../test")):
            assert s.rpc("tools/call", name="replace_dialogue", arguments=dict(req, **bad))["isError"]
        saved = post(url, "replace-line", **req)
        assert saved["revision"] == 2 and (root / saved["clip"]).is_file()
        assert (root / "exports/original.mp4").is_file()
        assert s.rpc("tools/call", name="replace_dialogue", arguments=req)["isError"]
    with session(binary) as s:
        s.call("open_project", project_root=str(root))
        state = s.call("get_media")
        updated = state["edit"]
        assert updated["captions"][1]["text"] == "丙"
        assert updated["tracks"][1]["volume"] == .65
        assert updated["tracks"][2]["delay"] == edit["tracks"][2]["delay"] + 1
        t = json.loads((root/"project.storyseed").read_text(encoding="utf8"))["compositions"][0]["timeline"]
        assert t["actors"][0]["actions"][1]["start"] == actor["actions"][1]["start"] + 24
        assert t["frames"] == timeline["frames"] + 24
        assert t["dialogue"][2]["delay"] == updated["captions"][2]["start"]
        req.update(animation=state["canvases"][0]["animation"], revision=2,
                   source=edit["tracks"][1]["source"])
        assert s.call("replace_dialogue", **req)["revision"] == 3
        state = s.call("get_media")
        assert state["canvases"][0]["frames"] == timeline["frames"]
        state["edit"]["captions"][1]["text"] = "手工改的字幕"
        s.call("set_edit", revision=3, edit=state["edit"])
        req.update(revision=4, animation=state["canvases"][0]["animation"], source=take["source"])
        before = (root/"project.storyseed").read_bytes()
        assert s.rpc("tools/call", name="replace_dialogue", arguments=req)["isError"]
        assert (root/"project.storyseed").read_bytes() == before
        print("PASS: cached audition, longer/shorter takes, retiming, volume, reload, conflicts")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("binary")
    with tempfile.TemporaryDirectory() as tmp:
        verify(str(Path(parser.parse_args().binary).resolve()), Path(tmp))
