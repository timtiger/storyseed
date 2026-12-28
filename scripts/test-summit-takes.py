"""Replay every alternative from the editable summit project on a private copy.

Requires the local media processor. Does not synthesize speech, update the input
directory, or compare files produced by different processor versions.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import runpy
import shutil
import tempfile

summit = runpy.run_path(str(Path(__file__).with_name("summit.py")))


def digest(path):
    return hashlib.sha256(Path(path).read_bytes()).digest()


def render(server, name):
    revision = server.call("get_media")["revision"]
    result = server.call("export_edit", revision=revision, filename=name)
    return result["frames"], digest(result["path"])


def performance(server, cid):
    return server.call("get_composition_info", composition_id=cid)["timeline"]


def replace(server, project, cid, line, character, source):
    state = server.call("get_media")
    page = next(c for c in state["canvases"] if c["id"] == cid)
    reply = server.call("replace_dialogue", composition_id=cid, revision=state["revision"],
                        animation=page["animation"], line=line, character=character, source=source)
    server.call("open_project", project_root=str(project))
    new = server.call("get_media")
    assert new["revision"] == reply["revision"] == state["revision"] + 1
    clips = state["edit"]["clips"]
    changed = [a["shot"] for a, b in zip(clips, new["edit"]["clips"], strict=True) if a != b]
    assert changed == [cid], changed
    assert performance(server, cid)["dialogue"][line]["source"] == source
    return project / reply["clip"]


def verify(server, project, selected):
    server.call("open_project", project_root=str(project))
    media = server.call("get_media")
    edit = media["edit"]
    shots = [dict(composition_id=c["id"], animation=c["animation"]) for c in media["canvases"]]
    assert len(shots) == 6 and len(edit["captions"]) == 12, "Expected the six-shot summit example"
    takes = {}
    for asset in media["sources"]:
        if speech := asset.get("speech"):
            takes.setdefault(speech["text"], []).append(asset["source"])
    assert len(takes) == 12 and all(len(ids) == 3 for ids in takes.values()), "Need all 36 recordings"

    # Rebuild a baseline on the same machine, using the same codec for both exports.
    server.call("assemble_dialogue", revision=media["revision"], shots=shots, replace=True,
                crossfade=edit["crossfade"])
    baseline = render(server, "baseline.mp4")
    clips = server.call("get_media")["edit"]["clips"]
    total = 0
    for number, clip in enumerate(clips, 1):
        if selected and number != selected:
            continue
        cid = clip["shot"]
        before = performance(server, cid)
        expected = digest(project / clip["source"])
        for line, cue in enumerate(before["dialogue"]):
            source = cue["source"]
            choices = next(ids for ids in takes.values() if source in ids)
            for alt in choices:
                if alt == source:
                    continue
                replace(server, project, cid, line, cue["character"], alt)
                restored = replace(server, project, cid, line, cue["character"], source)
                now = performance(server, cid)
                for key in ("frames", "actors", "high_fives", "lights"):
                    assert now.get(key) == before.get(key), (cid, line, alt, key)
                assert digest(restored) == expected, (cid, line, alt)
                total += 1
                print("Restored", cid, line, alt, flush=True)
    assert total == (4 if selected else 24)
    assert render(server, "restored.mp4") == baseline
    print("PASS:", total, "round trips with reopen, identical", baseline[0], "frame export")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("binary", type=Path)
    parser.add_argument("project", type=Path, help="Directory with project.storyseed and 36 recordings")
    parser.add_argument("--shot", type=int, choices=range(1, 7))
    args = parser.parse_args()
    if ffmpeg := shutil.which("ffmpeg"):
        os.environ.setdefault("STORYSEED_FFMPEG", ffmpeg)
    with tempfile.TemporaryDirectory() as tmp:
        os.environ["STORYSEED_VOICE_HOME"] = tmp
        project = Path(tmp) / "roundtrip"
        manifest = json.loads((args.project / "project.storyseed").read_bytes())
        summit["copy_project"](args.project.resolve(), project, manifest)
        with summit["session"](str(args.binary.resolve())) as server:
            verify(server, project, args.shot)


if __name__ == "__main__":
    main()
