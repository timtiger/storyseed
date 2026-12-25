"""Exercise every bundled scene via the local free MCP. Does not install or publish."""
import argparse
import io
import json
from pathlib import Path
import runpy
import tempfile

from PIL import Image, ImageChops

# Only these rectangles may change after an override. Check each one independently.
COPY_CASES = {
    "poster": ({"title": "夏夜海岸独立音乐人与城市露天演出计划", "date": "08.16",
                "event": "首届海边原创音乐节", "series": "S E A S I D E   /   0 8"},
               [(58, 46, 662, 83), (58, 86, 662, 232), (56, 800, 288, 874), (300, 805, 662, 860)]),
    "ui": ({"title": "周末亲子海边自然观察与灯塔徒步", "button": "报名参加本周日的海岸观察活动"},
           [(41, 76, 434, 149), (55, 692, 425, 746)]),
    "comic": ({"left": "周末要不要一起去看海边的日出？", "right": "好呀！记得叫上我和小猫。"},
              [(80, 66, 410, 138), (550, 66, 878, 138)]),
    "map": ({"title": "松溪公园亲子自然观察步行路线图"}, [(24, 8, 555, 96)]),
    "education": ({"title": "一滴水从海洋出发，如何回到海洋？"}, [(24, 7, 603, 96)]),
}


EDITS = json.loads((Path(__file__).resolve().parents[1] / "docs/examples/starter-edits.json").read_text(encoding="utf-8"))


def check_comic_regions(binary):
    """A single actor edit must not affect the other panel, pet or speech bubbles."""
    with tempfile.TemporaryDirectory() as tmp, session(binary) as s:
        def render(**changes):
            cid = s.call("create_composition", name="panel", starter="comic", **changes)["composition_id"]
            return Image.open(io.BytesIO(s.call("get_canvas", composition_id=cid))).convert("RGB")

        for index, (options, boxes) in enumerate([
            (dict(starter_figures={"right_person": {"pose": "stride", "bounds": [53, 33, 79, 90]}}),
             [(492, 175, 764, 509)]),
            (dict(starter_colors={"coat": "#7D448E"}), [(35, 175, 330, 509), (491, 175, 765, 509)]),
            (dict(starter_figures={"left_pet": {"subject": "fox"}}), [(278, 265, 456, 510)]),
            (dict(starter_text=EDITS["comic"]["starter_text"]), [(80, 66, 410, 138), (550, 66, 878, 138)]),
        ]):
            s.call("create_project", parent_dir=tmp, project_name="case"+str(index))
            diff = ImageChops.difference(render(), render(**options))
            for box in boxes:
                assert diff.crop(box).getbbox(), (options, "missing change", box)
                diff.paste((0, 0, 0), box)
            assert not diff.getbbox(), (options, "unexpected pixels", diff.getbbox())
    print("Comic pose and position, shared coat, pet and two-line dialogue isolated")


def check_edit(s, name, recipe, original, output):
    compact = s.call("help", starter=name, compact=True)
    assert "steps" not in compact
    for key in ("starter_text", "starter_colors", "starter_figures", "two_line_fields"):
        assert compact[key] == recipe[key]
    colors = compact["starter_colors"]
    if not colors:
        return
    changes = EDITS.get(name, {"starter_colors": {next(iter(colors)): "#90F132"}})
    options = {k: v for k, v in changes.items() if k != "background"}
    edited = s.call("help", starter=name, **options)
    steps = edited["steps"]
    if name == "comic":
        for invalid in ({"starter_colors": {"coat": "invalid"}},
                        {"starter_figures": {"right_person": {"bounds": [4, 33, 33, 91]}}},
                        {"starter_figures": {"left_pet": {"pose": "jump"}}},
                        {"starter_text": {"left": "a\nb\nc"}}):
            result = s.rpc("tools/call", name="create_composition",
                           arguments=dict(name="bad", starter=name, **invalid))
            assert result.get("isError"), invalid
        assert s.call("get_project_info")["composition_count"] == 0
    if name in ("poster", "comic", "ui"):
        texts = [c["text"] for step in steps for c in step["arguments"].get("commands", [])
                 if c["type"] == "text"]
        for field in compact["two_line_fields"]:
            content = changes["starter_text"][field].replace("\n", "")
            assert any(a+b == content for a, b in zip(texts, texts[1:])), (field, texts)
    target = s.call("create_composition", name="edited", starter=name, **changes)["composition_id"]
    image = s.call("get_canvas", composition_id=target)
    assert image != original, name
    settings = edited["canvas"]
    if "background" in changes:
        settings["background"] = changes["background"]
    copy = s.call("create_composition", name="steps", **settings)["composition_id"]
    replay(s, steps, copy)
    assert image == s.call("get_canvas", composition_id=copy), name
    s.call("undo", composition_id=target)
    assert image != s.call("get_canvas", composition_id=target)
    s.call("redo", composition_id=target)
    assert image == s.call("get_canvas", composition_id=target)
    if output and name in EDITS:
        (output / (name + "-edit.png")).write_bytes(image)
    return target, image


def check_copy(s, name, recipe, original, output):
    changes, regions = COPY_CASES[name]
    assert changes.keys() <= recipe["starter_text"].keys()
    for bad in ({"typo": "wrong"}, {next(iter(changes)): "长" * 100}):
        error = s.rpc("tools/call", name="create_composition",
                      arguments=dict(name="invalid", starter=name, starter_text=bad))
        assert error.get("isError"), (name, bad)
    assert s.call("get_project_info")["composition_count"] == 1
    cid = s.call("create_composition", name="custom", starter=name,
                 starter_text=changes)["composition_id"]
    edited = s.call("get_canvas", composition_id=cid)
    with Image.open(io.BytesIO(original)) as before, Image.open(io.BytesIO(edited)) as after:
        diff = ImageChops.difference(before.convert("RGB"), after.convert("RGB"))
        for box in regions:
            assert diff.crop(box).getbbox(), (name, "no text change", box)
            diff.paste((0, 0, 0), box)
        assert not diff.getbbox(), (name, "unexpected edit", diff.getbbox())
    if output:
        output.mkdir(exist_ok=True, parents=True)
        (output / (name + "-custom.png")).write_bytes(edited)

session = runpy.run_path(str(Path(__file__).with_name("test-plan-boundaries.py")))["session"]


def choices(schema):
    if isinstance(schema, dict):
        if "enum" in schema and "logo" in schema["enum"]:
            return schema["enum"]
        return next((v for item in schema.values() if (v := choices(item))), None)
    if isinstance(schema, list):
        return next((v for item in schema if (v := choices(item))), None)


def replay(s, steps, cid):
    for step in steps:
        assert step["tool"] in {"draw", "draw_curves", "draw_figure", "draw_scene"}
        args = step["arguments"]
        assert args["composition_id"] == "YOUR_ID"
        s.call(step["tool"], **dict(args, composition_id=cid))


def vary(name, steps):
    """One deliberate content change per scene, keeping the canvas fixed."""
    first = steps[0]["arguments"]
    if name in {"interior", "transport", "portrait", "food"}:
        # Change upholstery, van paint, portrait halo, or bowl rim.
        source = {"interior": "#378782", "transport": "#E55136",
                  "portrait": "#FFCD73", "food": "#22747C"}[name]
        for step in steps:
            for command in step["arguments"].get("commands", []):
                if command.get("fill") == source:
                    command["fill"] = "#8055A0"
    elif name == "architecture":
        first["style"] = "ink"
    elif name == "solids":
        first["view"] = "left"
    elif name == "figure":
        first["pose"] = "jump"
    elif name == "still_life":
        first["light"] = "top_right"
    elif name == "ink_wash":
        first["commands"][0]["fill"] = "#B8A655"
    elif name == "graphite":
        for stroke in first["strokes"]:
            if stroke["brush"] == "graphite":
                stroke["grade"] = "2b"
    elif "strokes" in first:
        first["strokes"][0]["color"] = "#7360AB"
    else:
        commands = first["commands"]
        label = next((c for c in commands if c["type"] == "text"), None)
        if label:
            if name == "ui":
                label["text"] = "8:26"
            else:
                label["text"] = "晨光"
        else:
            commands[0]["fill"] = "#B84E45"


def check(binary, name, output):
    with tempfile.TemporaryDirectory() as tmp:
        with session(binary) as s:
            recipe = s.call("help", starter=name)
            settings = recipe["canvas"]
            s.call("create_project", parent_dir=tmp, project_name=name)
            bad = s.rpc("tools/call", name="create_composition",
                        arguments=dict(name="bad", starter=name, resolution="4k"))
            assert bad.get("isError"), name
            cid = s.call("create_composition", name=name, starter=name)["composition_id"]
            assert s.call("get_project_info")["composition_count"] == 1
            target = dict(composition_id=cid)
            original = s.call("get_canvas", **target)
            info = s.call("inspect_canvas", **target)["inspect"]
            assert info["command_count"] > 0
            s.call("undo", **target)
            assert s.call("get_canvas", **target) != original, (name, "empty last group")
            s.call("redo", **target)
            assert s.call("get_canvas", **target) == original
            copy = s.call("create_composition", name="source", **settings)["composition_id"]
            assert s.call("get_canvas", composition_id=copy) != original
            replay(s, recipe["steps"], copy)
            assert s.call("get_canvas", composition_id=copy) == original, (name, "source mismatch")
            s.denied("create_composition", name="extra", starter=name)
            s.call("save_project")
            s.check_manifest(Path(tmp) / name)
        with session(binary) as s:
            opened = s.call("open_project", project_root=str(Path(tmp) / name))
            assert opened["composition_count"] == 2
            assert s.call("get_canvas", **target) == original
            saved = s.call("export_composition", **target, filename=name+".png")
            assert Path(saved["path"]).read_bytes() == original
            with Image.open(io.BytesIO(original)) as image:
                assert image.size == (settings["width"], settings["height"])
                assert any(lo != hi for lo, hi in image.getextrema())
            s.call("create_project", parent_dir=tmp, project_name=name+"-variation")
            changed = s.call("create_composition", name="variation", **settings)["composition_id"]
            vary(name, recipe["steps"])
            replay(s, recipe["steps"], changed)
            assert s.call("get_canvas", composition_id=changed) != original, (name, "unchanged")
            if name in COPY_CASES:
                check_copy(s, name, recipe, original, output)
            if output:
                output.mkdir(exist_ok=True, parents=True)
                (output / (name+".png")).write_bytes(original)
            s.call("create_project", parent_dir=tmp, project_name=name+"-edit")
            edit = check_edit(s, name, recipe, original, output)
            if edit:
                s.call("save_project")
        if edit:
            with session(binary) as s:
                s.call("open_project", project_root=str(Path(tmp) / (name+"-edit")))
                assert s.call("get_canvas", composition_id=edit[0]) == edit[1]
        print(name, settings["width"], settings["height"], info["command_count"], "OK", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--output", type=Path, help="write native PNG examples")
    args = parser.parse_args()
    if not __debug__:
        parser.error("enable assertions")
    binary = args.binary.resolve()
    with session(binary) as server:
        assert "starter" in server.call("help")["help"]
        schemas = {t["name"]: t["inputSchema"] for t in server.rpc("tools/list")["tools"]}
        names = choices(schemas["create_composition"])
        assert names and names == choices(schemas["help"]), schemas["help"]
        assert {"interior", "transport", "portrait", "food", "map", "education"} <= set(names), names
        assert COPY_CASES.keys() <= set(names)
        assert EDITS.keys() <= set(names)
        for tool in ("help", "create_composition"):
            assert {"starter_colors", "starter_figures", "starter_text"} <= schemas[tool]["properties"].keys()
    check_comic_regions(binary)
    for name in names:
        check(binary, name, args.output)
    print(len(names), "starter scenes passed")

