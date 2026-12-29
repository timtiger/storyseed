"""Offline MCP checks. Never submit a billable synthesis request."""
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
from unittest.mock import patch

dub = runpy.run_path(str(Path(__file__).with_name("test-dubbing.py")))
key = "STORYSEED_DOUBAO_API_KEY"


def verify(binary, parent):
    voice = "zh_female_vv_uranus_bigtts"
    root = dub["fixture"](binary, parent)
    manifest = root / "project.storyseed"
    data = json.loads(manifest.read_bytes())
    data["assets"][0]["speech"] = dict(engine="doubao", voice=voice, text="甲")
    manifest.write_text(json.dumps(data), encoding="utf8")
    with patch.dict(os.environ, {key: "test-secret-never-send"}):
        raw = subprocess.check_output([binary, "voices", "status"])
        assert b"test-secret-never-send" not in raw
        assert json.loads(raw)["speech"]["doubao"]["configured"]
    with dub["session"](binary) as s:
        s.call("open_project", project_root=str(root))
        s.call("set_voices", engine="doubao", voices={"a": voice})
    with dub["session"](binary) as s:
        s.call("open_project", project_root=str(root))
        info = s.call("get_media")
        assert info["cast"]["doubao"] == {"a": voice}
        assert not info["speech"]["doubao"]["configured"]
        request = dict(engine="doubao", lines=[dict(character="a", text="甲")]*2)
        result = s.call("synthesize_dialogue", **request)
        assert result["reused"] == 2 and result["created"] == 0
        assert result["captions"][1]["start"] == 1.5
        before = manifest.read_bytes()
        request["lines"] = [dict(character="a", text="乙")]
        for extra, expected in [({}, "allow_cloud"), ({"allow_cloud": True}, key)]:
            error = s.rpc("tools/call", name="synthesize_dialogue", arguments=dict(request, **extra))
            assert error["isError"] and expected in error["content"][0]["text"], error
        assert manifest.read_bytes() == before
        assert b"allow_cloud" not in before
        print("PASS: key redaction, saved cast, offline WAV reuse, captions, consent and missing-key checks")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp, patch.dict(os.environ, {key: ""}):
        verify(str(Path(sys.argv[1]).resolve()), Path(tmp))
