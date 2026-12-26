"""Exercise every bundled scene via the local free MCP. Does not install or publish."""
import argparse
import io
import json
import math
from pathlib import Path
import runpy
import tempfile

from PIL import Image, ImageChops

# Only these rectangles may change after an override. Check each one independently.
COPY_CASES = {
    "product": ({"name": "青岚果园日晒金桔", "caption": "夏季限定\n零添加  /  250 mL"},
                [(278, 367, 442, 448), (60, 632, 660, 703)]),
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
    elif name == "solids":
        first["view"] = "left"
    elif name == "figure":
        steps[1]["arguments"]["pose"] = "jump"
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


RESPONSIVE = ("figure", "architecture", "landscape", "game", "interior", "transport", "portrait", "logo", "education", "product", "food", "map", "diagram", "chart", "comic", "poster", "ui")


def check_product_steps(commands, options, w, h):
    colors = options["starter_colors"]
    label = next(c for c in commands if c.get("fill") == colors["label"])
    body = next(c for c in commands if c.get("fill") == colors["bottle"])
    assert math.isclose(body["width"]/body["height"], 190/480)
    assert math.isclose(label["width"]/label["height"], 174/270)
    seal = next(c for c in commands if c.get("fill") == colors["seal"])
    assert seal["rx"] == seal["ry"]
    words = [c for c in commands if c["type"] == "text"]
    name = options["starter_text"]["name"]
    assert "".join(c["text"] for c in words[:2]) == name
    assert words[2]["text"] == options["starter_text"]["flavor"]
    assert [c["text"] for c in words[3:5]] == options["starter_text"]["caption"].splitlines()
    for c in words[:3]:
        assert math.isclose(c["x"], label["x"] + label["width"]/2)
        assert label["y"] < c["y"] < label["y"] + label["height"]
    for c in words:
        assert 0 < c["x"] < w and c["font_size"] < c["y"] < h
    if max(w, h) >= 1.25 * min(w, h):
        assert [c["text"] for c in words[5:]] == [c["text"] for c in words[:2]]
        if w > h:
            assert all(c["x"] < w/2 < body["x"] for c in words[3:])
        else:
            assert words[-1]["y"] < body["y"]
    else:
        assert len(words) == 5
    if w < h * 1.25:
        assert words[3]["y"] > body["y"] + body["height"]


def check_product_pixels(binary):
    """Subtract a replay without the bottle name to catch glyph overhangs."""
    with tempfile.TemporaryDirectory() as tmp, session(binary) as s:
        cases = [(720, 720, "青岚果园日晒金桔"), (960, 540, "South Coast Citrus"),
                 (540, 960, "山野\n鲜榨"), (320, 800, "橙光果园限定金桔原汁"),
                 (800, 320, "青岚夏日果园鲜榨限定金桔饮品")]
        for i, (w, h, name) in enumerate(cases):
            s.call("create_project", parent_dir=tmp, project_name=f"brand{i}")
            args = dict(starter="product", width=w, height=h, starter_text={"name": name})
            recipe = s.call("help", **args)
            cid = s.call("create_composition", name="original", **args)["composition_id"]
            copy = s.call("create_composition", name="copy", **recipe["canvas"])["composition_id"]
            commands = recipe["steps"][0]["arguments"]["commands"]
            colors = recipe["starter_colors"]
            label = next(c for c in commands if c.get("fill") == colors["label"])
            seal = next(c for c in commands if c.get("fill") == colors["seal"])
            flavor = next(c for c in commands if c.get("text") == recipe["starter_text"]["flavor"])
            commands[:] = [c for c in commands if not (c["type"] == "text" and c is not flavor
                           and math.isclose(c["x"], flavor["x"]) and label["y"] < c["y"] < flavor["y"])]
            replay(s, recipe["steps"], copy)
            before, after = [Image.open(io.BytesIO(s.call("get_canvas", composition_id=k))).convert("RGB")
                             for k in (cid, copy)]
            bounds = ImageChops.difference(before, after).getbbox()
            assert bounds, (name, "missing brand")
            left, top, right, bottom = bounds
            assert label["x"] < left < right < label["x"] + label["width"], (name, bounds)
            assert seal["cy"] + seal["ry"] < top < bottom < flavor["y"] - flavor["font_size"], (name, bounds)
    print("Product: five rendered brand names inside label, clear of seal and flavor")


def check_food_steps(recipe, items):
    assert recipe["starter_toppings"] == items
    cx, cy, radius = recipe["food"]["bowl"]
    assert any(c["rx"] == c["ry"] and math.isclose(c["rx"], radius)
               for c in recipe["steps"][0]["arguments"]["commands"] if c["type"] == "ellipse"
               and math.isclose(c["cx"], cx) and math.isclose(c["cy"], cy))
    portions = recipe["food"]["portions"]
    assert len(portions) == len(items) == len(recipe["steps"]) - 2
    for index, (x, y, r) in enumerate(portions):
        assert math.hypot(x-cx, y-cy) + r < radius * .78
        for u, v, other in portions[:index]:
            assert math.hypot(x-u, y-v) > r + other


def check_food_cases(binary):
    with tempfile.TemporaryDirectory() as tmp, session(binary) as s:
        s.call("create_project", parent_dir=tmp, project_name="food")
        for invalid in [dict(starter="map", starter_toppings=[]),
                        dict(starter="food", starter_colors={"rim": "pink"}),
                        *(dict(starter="food", starter_toppings=v)
                          for v in (None, "egg", ["fish"], ["egg"]*7))]:
            for tool in ("help", "create_composition"):
                args = invalid if tool == "help" else dict(invalid, name="invalid")
                try:
                    result = s.rpc("tools/call", name=tool, arguments=args)
                except RuntimeError as error:
                    assert "-32602" in str(error), error
                else:
                    assert result.get("isError"), args
        assert s.call("get_project_info")["composition_count"] == 0
        choices = s.call("help", starter="food", compact=True)["food"]["choices"]
        for w, h in [(960, 540), (720, 720), (540, 960), (320, 800), (800, 320)]:
            for count in range(7):
                items = choices[:count]
                recipe = s.call("help", starter="food", starter_toppings=items, width=w, height=h)
                check_food_steps(recipe, items)

        # Change one portion without disturbing the adjacent egg or the rest of the table.
        def render(items):
            args = dict(starter="food", starter_toppings=items)
            cid = s.call("create_composition", name="meal", **args)["composition_id"]
            return Image.open(io.BytesIO(s.call("get_canvas", composition_id=cid))).convert("RGB")

        for i, item in enumerate(choices):
            s.call("create_project", parent_dir=tmp, project_name=f"swap{i}")
            items = ["egg"]*6
            x, y, r = s.call("help", starter="food", starter_toppings=items)["food"]["portions"][i%6]
            items[i%6] = item
            before = render(items)
            items[i%6] = choices[i-1]
            diff = ImageChops.difference(before, render(items))
            box = diff.getbbox()
            assert box
            assert all(math.hypot(px-x, py-y) <= r+2 for px in range(box[0], box[2])
                       for py in range(box[1], box[3]) if diff.getpixel((px, py)) != (0, 0, 0))
    print("Food: 35 layouts, 8 isolated swaps and invalid inputs OK")


def check_comic_steps(recipe, labels, w, h):
    steps = recipe["steps"]
    commands = steps[0]["arguments"]["commands"]
    frames = [c for c in commands if c.get("fill") == recipe["starter_colors"]["ink"]]
    bubbles = [c for c in commands if c.get("fill") == recipe["starter_colors"]["bubble"]]
    actors = [s["arguments"] for s in steps if s["tool"] == "draw_figure"]
    assert len(actors) == 4 and len(frames) == len(bubbles) == 2
    assert actors[0]["pose"] == "stride" and actors[1]["pose"] == "jump"
    assert actors[0]["color"] == actors[1]["color"] == EDITS["comic"]["starter_colors"]["coat"]
    assert actors[2]["subject"] == actors[3]["subject"] == "fox"
    axis, span = ("y", "height") if w <= h else ("x", "width")
    assert frames[0][axis] + frames[0][span] < frames[1][axis]
    for i, key in enumerate(("left", "right")):
        bubble = bubbles[i]
        lines = [c for c in commands if c["type"] == "text"
                 and bubble["x"] < c["x"] < bubble["x"] + bubble["width"]
                 and bubble["y"] < c["y"] < bubble["y"] + bubble["height"]]
        assert "".join(c["text"] for c in lines) == labels[key].replace("\n", "")
        for actor in actors[i::2]:
            assert "figure_slot" not in actor
            l, t, r, b = actor["bounds"]
            assert frames[i]["x"] < (l+r)*w/200 < frames[i]["x"] + frames[i]["width"]
            assert bubble["y"] + bubble["height"] < t*h/100 < b*h/100 < frames[i]["y"] + frames[i]["height"]


def check_comic_overlap(binary):
    # Render each actor alone on identical paper to detect shared painted pixels.
    with tempfile.TemporaryDirectory() as tmp, session(binary) as s:
        for width, height in [(960, 540), (540, 960), (720, 720)]:
            s.call("create_project", parent_dir=tmp, project_name=f"overlap{width}")
            size = dict(starter="comic", width=width, height=height)
            impossible = {"left_pet": {"bounds": [3, 32, 48, 94]},
                          "left_person": {"bounds": [3, 32, 48, 94]}}
            for tool in ("help", "create_composition"):
                args = dict(size, starter_figures=impossible)
                if tool == "create_composition":
                    args["name"] = "invalid"
                assert s.rpc("tools/call", name=tool, arguments=args).get("isError")
            assert s.call("get_project_info")["composition_count"] == 0
            changes = {"left_pet": {"bounds": [18, 45, 35, 90]}}
            recipe = s.call("help", **size, starter_figures=changes)
            assert "left_pet" in recipe["adjusted_figures"]
            masks = []
            for index in (1, 3):
                cid = s.call("create_composition", name=str(index), **recipe["canvas"])["composition_id"]
                def pixels():
                    return Image.open(io.BytesIO(s.call("get_canvas", composition_id=cid))).convert("RGB")
                paper = pixels()
                replay(s, [recipe["steps"][index]], cid)
                diff = ImageChops.difference(paper, pixels())
                r, g, b = diff.split()
                mask = ImageChops.lighter(r, ImageChops.lighter(g, b))
                assert mask.getbbox()
                masks.append(mask)
            assert not ImageChops.darker(*masks).getbbox(), (width, height)
    print("Separated comic actors have disjoint pixels in all three layouts")


def check_route_steps(recipe, items):
    """Match the visible foreground to the requested stop and bend order."""
    meta = recipe["map"]
    assert not meta["sample"] and recipe["starter_route"] == items
    cmds = recipe["steps"][-1]["arguments"]["commands"]
    scale = min(recipe["canvas"]["width"], recipe["canvas"]["height"]) / 640
    lines = [c for c in cmds if c["type"] == "line" and math.isclose(c["width"], 10*scale)]
    marks = [c for c in cmds if c["type"] == "ellipse" and math.isclose(c["rx"], 19*scale)]
    assert len(lines) == len(items)-1
    points = [(c["x1"], c["y1"]) for c in lines] + [(lines[-1]["x2"], lines[-1]["y2"])]
    assert [(c["x2"], c["y2"]) for c in lines] == points[1:]
    labels = [c for c in cmds if c["type"] == "rect" and c.get("radius") == 9*scale]
    if isinstance(items[0], str):
        assert meta["automatic"]
        stops = list(zip(items, points))
    else:
        assert not meta["automatic"]
        x, y, w, h = meta["plot_px"]
        for entry, (px, py) in zip(items, points):
            assert math.isclose(px, x+w*entry[-2]/100) and math.isclose(py, y+h*entry[-1]/100)
        stops = [(e[0], p) for e, p in zip(items, points) if len(e) == 3]
    assert len(stops) == len(marks) == len(labels) == meta["stops"]
    assert marks[-1]["fill"] == lines[0]["color"] != marks[0]["fill"]
    boxes = []
    for (name, point), marker, label in zip(stops, marks, labels):
        assert (marker["cx"], marker["cy"]) == point
        x, y = label["x"], label["y"]
        r, b = x+label["width"], y+label["height"]
        assert 0 < x < r < recipe["canvas"]["width"] and 0 < y < b < recipe["canvas"]["height"]
        words = [c["text"] for c in cmds if c["type"] == "text" and x < c["x"] < r and y < c["y"] < b]
        assert "".join(words).replace(" ", "") == name.replace(" ", "")
        for l, t, right, bottom in boxes:
            assert x > right or r < l or y > bottom or b < t
        boxes.append((x, y, r, b))
        for _, (u, v) in stops:
            assert math.hypot(max(x-u, 0, u-r), max(y-v, 0, v-b)) > 23*scale
        for (ax, ay), (bx, by) in zip(points, points[1:]):
            for i in range(101):
                u, v = ax+(bx-ax)*i/100, ay+(by-ay)*i/100
                assert not (x < u < r and y < v < b)


def check_route_cases(binary, output):
    with tempfile.TemporaryDirectory() as tmp, session(binary) as s:
        s.call("create_project", parent_dir=tmp, project_name="routes")
        for route in ([], ["A"], ["A"]*11, ["A", " "], ["A", "W"*240], ["A", ["B", 20, 20]],
                      [["A", 20, 20], [40, 40]], [["A", 20, 20], ["B", 101, 60]],
                      [["A", 20, 20], ["B", 21, 21]], [["A", 0, 0], ["B", 80, 80], ["C", 40, 40]]):
            args = dict(starter="map", starter_route=route)
            assert s.rpc("tools/call", name="help", arguments=args).get("isError")
            assert s.rpc("tools/call", name="create_composition", arguments=dict(name="bad", **args)).get("isError")
        assert s.call("get_project_info")["composition_count"] == 0
        names = ["海岸自然教育中心", "古渡口", "观潮亭", "红树林木栈道", "候鸟迁徙观察平台",
                 "灯塔", "旧码头", "潮间带研究站", "海湾书屋", "北门"]
        for w, h in [(960, 540), (720, 720), (540, 960), (320, 800), (800, 320)]:
            for count in range(2, 11):
                opts = dict(starter="map", width=w, height=h, starter_route=names[:count])
                recipe = s.call("help", **opts)
                check_route_steps(recipe, names[:count])
                if count == 10 and w == h:
                    cid = s.call("create_composition", name="auto", **opts)["composition_id"]
                    png = s.call("get_canvas", composition_id=cid)
                    if output:
                        output.mkdir(exist_ok=True, parents=True)
                        (output / "map-auto.png").write_bytes(png)
        print("Map 45 automatic layouts, rejected inputs and ten-stop rendering OK")


def check_diagram_steps(recipe, nodes):
    """Match each arrow to consecutive cards and each line of text to its own card."""
    cmds = recipe["steps"][0]["arguments"]["commands"]
    cards = [c for c in cmds if c["type"] == "rect"]
    arrows = [c for c in cmds if c["type"] == "arrow"]
    assert len(cards) == len(nodes) == len(arrows)+1
    assert recipe["starter_steps"] == nodes and not recipe["diagram"]["sample"]
    w, h = recipe["canvas"]["width"], recipe["canvas"]["height"]
    boxes = [(c["x"], c["y"], c["x"]+c["width"], c["y"]+c["height"]) for c in cards]
    for i, (left, top, right, bottom) in enumerate(boxes):
        assert 0 < left < right < w and 0 < top < bottom < h
        for l, t, r, b in boxes[:i]:
            assert right < l or left > r or top > b or bottom < t
        lines = [c["text"] for c in cmds if c["type"] == "text"
                 and left < c["x"] < right and top < c["y"] < bottom]
        node = nodes[i]
        expected = node if isinstance(node, str) else node["title"] + node.get("detail", "")
        assert lines[0] == f"{i+1:02}" and "".join(lines[1:]).replace(" ", "") == expected.replace(" ", "")
        if i == len(arrows):
            break
        l, t, r, b = boxes[i+1]
        a = arrows[i]
        x1, y1, x2, y2 = (a[k] for k in ("x1", "y1", "x2", "y2"))
        assert math.hypot(x2-x1, y2-y1) > a["head_size"] > 0
        if y1 == y2:
            assert top < y1 < bottom and t < y2 < b
            assert right < x1 < x2 < l or r < x2 < x1 < left
        else:
            assert left < x1 == x2 < right and l < x2 < r and bottom < y1 < y2 < t


def check_diagram_cases(binary, output):
    with tempfile.TemporaryDirectory() as tmp, session(binary) as s:
        s.call("create_project", parent_dir=tmp, project_name="diagram")
        for invalid in [dict(starter="chart", starter_steps=["A", "B"]),
                        dict(starter="diagram", starter_data=[["A", 1]]),
                        *(dict(starter="diagram", starter_steps=items) for items in (
                            [], ["A"], ["A"]*11, ["A", " "], ["A", "W"*300],
                            ["A", {"title":"B", "detail":"abc\ndef"}]))]:
            assert s.rpc("tools/call", name="help", arguments=invalid).get("isError")
            assert s.rpc("tools/call", name="create_composition",
                         arguments=dict(name="bad", **invalid)).get("isError")
        assert s.call("get_project_info")["composition_count"] == 0
        nodes = ["明确本次作品的主题和读者", {"title":"绘制初稿", "detail":"先确定明暗关系和主体位置"},
                 "校对文案与图形", "复核并导出", "归档"]
        opts = dict(starter="diagram", starter_steps=nodes, width=900, height=630)
        recipe = s.call("help", **opts)
        check_diagram_steps(recipe, nodes)
        assert not recipe["starter_text"]["subtitle"]
        assert any(c["type"] == "text" and nodes[0].startswith(c["text"])
                   and c["text"] != nodes[0] for c in recipe["steps"][0]["arguments"]["commands"])
        cid = s.call("create_composition", name="long", **opts)["composition_id"]
        image = s.call("get_canvas", composition_id=cid)
        if output:
            output.mkdir(exist_ok=True, parents=True)
            (output / "diagram-long.png").write_bytes(image)
        for w, h in [(960, 540), (720, 720), (540, 960), (320, 800), (800, 320)]:
            for count in range(2, 11):
                flow = dict(EDITS["diagram"], starter="diagram", width=w, height=h)
                steps = (flow["starter_steps"]*2)[:count]
                flow["starter_steps"] = steps
                check_diagram_steps(s.call("help", **flow), steps)
                if count == 10 and w == h:
                    cid = s.call("create_composition", name="dense", **flow)["composition_id"]
                    assert s.call("get_canvas", composition_id=cid)
    print("Diagram mixed labels, wrapping, rejected inputs and 45 layout checks OK")


def check_chart_steps(recipe, data):
    """Infer the scale from rendered guides, then independently check each rectangle."""
    info = recipe["chart"]
    assert not info["sample"] and recipe["starter_data"] == data
    rows = info["layout"] == "rows"
    pos, extent = ("x", "width") if rows else ("y", "height")
    commands = recipe["steps"][0]["arguments"]["commands"]
    words = [c["text"] for c in commands if c["type"] == "text"]
    levels = sorted({c[pos+"1"] for c in commands if c["type"] == "line"}, reverse=not rows)
    ticks = list(map(float, info["ticks"]))
    assert len(levels) == len(ticks) and len(levels) >= 2 and set(info["ticks"]) <= set(words)
    assert ticks[0] <= min(n for _, n in data) and ticks[-1] >= max(n for _, n in data)
    zero = levels[ticks.index(0)]
    unit = (levels[-1] - levels[0]) / (ticks[-1] - ticks[0])
    for level, tick in zip(levels, ticks):
        assert math.isclose(level, zero + unit*tick, abs_tol=1e-5)
    bars = iter(c for c in commands if c["type"] == "rect")
    labels = iter(words)
    last = -1
    for label, value in data:
        assert label in labels and str(value) in words, (label, value, words)
        if value == 0:
            continue
        bar = next(bars)
        category = bar["y" if rows else "x"]
        assert category > last
        last = category
        assert math.isclose(bar[pos], min(zero, zero + unit*value), abs_tol=1e-5)
        assert math.isclose(bar[extent], abs(unit*value), rel_tol=1e-6)
    assert next(bars, None) is None


def check_chart_cases(binary, output):
    with tempfile.TemporaryDirectory() as tmp, session(binary) as s:
        sample = s.call("help", starter="chart", compact=True)
        assert sample["chart"]["sample"] and len(sample["starter_data"]) == 6
        s.call("create_project", parent_dir=tmp, project_name="invalid")
        for starter, data in [("poster", [["A", 1]]), ("chart", []), ("chart", [[" ", 1]]),
                              ("chart", [["x", 1]] * 13), ("chart", [["x", 1e13]]),
                              ("chart", [["x", 1e-10]]), ("chart", [["W"*300, 1]])]:
            args = dict(starter=starter, starter_data=data)
            assert s.rpc("tools/call", name="help", arguments=args).get("isError")
            assert s.rpc("tools/call", name="create_composition",
                         arguments=dict(name="bad", **args)).get("isError")
        assert s.call("get_project_info")["composition_count"] == 0
        for case, data in {
            "zero": [["A", 0], ["B", 0]], "one": [["C", -5]],
            "negative": [["D", -15], ["E", -2]],
            "decimal": [["A", 0.31], ["B", -0.25], ["C", 0.31]],
            "long": [[f"湿地公园观测点 {i+1:02}", n] for i, n in enumerate(
                [12, 7, 18, 4, 15, 0, 16, 11, 3, 14, 9, 8])],
        }.items():
            s.call("create_project", parent_dir=tmp, project_name=case)
            args = dict(starter="chart", starter_data=data, width=720, height=720)
            if case == "long":
                args["starter_text"] = {"title": "各观测点记录的鸟种数", "subtitle": "单位：种  /  演示数据"}
            recipe = s.call("help", **args)
            check_chart_steps(recipe, data)
            if case != "long":
                assert not recipe["starter_text"]["subtitle"]
                assert recipe["starter_text"]["title"] != sample["starter_text"]["title"]
            if case == "decimal":
                assert all(c.get("fill") != recipe["starter_colors"]["highlight"]
                           for c in recipe["steps"][0]["arguments"]["commands"])
            cid = s.call("create_composition", name=case, **args)["composition_id"]
            image = s.call("get_canvas", composition_id=cid)
            if case == "long":
                assert recipe["chart"]["layout"] == "rows"
                if output:
                    output.mkdir(exist_ok=True, parents=True)
                    (output / "chart-long.png").write_bytes(image)
    print("Chart zero, single, negative, decimal, 12 long labels and rejected inputs OK")


def check_figure_cases(binary):
    """Measure each actor's real painted pixels separately, including mirrored shoes."""
    with tempfile.TemporaryDirectory() as tmp, session(binary) as s:
        s.call("create_project", parent_dir=tmp, project_name="invalid")
        for name, poses in [("figure", []), ("figure", ["wave"]*7), ("comic", ["wave"]),
                            ("figure", [{"pose": "stand", "skin": "#XYZ123"}]),
                            ("figure", [{"pose": "wave", "color": "red"}])]:
            for tool in ("help", "create_composition"):
                params = dict(starter=name, starter_poses=poses)
                if tool == "create_composition":
                    params["name"] = "invalid"
                assert s.rpc("tools/call", name=tool, arguments=params).get("isError"), params
        assert s.call("get_project_info")["composition_count"] == 0
        actions = ["stand", "wave", "stride", "jump", "jump", "stride"]
        for w, h in [(320, 800), (800, 320), (721, 721), (540, 960), (960, 540)]:
            for mirror in (False, True):
                s.call("create_project", parent_dir=tmp, project_name=f"actors-{w}-{h}-{mirror}")
                poses = [dict(pose=p, mirror=mirror) for p in actions]
                recipe = s.call("help", starter="figure", width=w, height=h, starter_poses=poses)
                frame = recipe["figure_layout"]
                side = frame["side"]
                cid = s.call("create_composition", name="measure", **recipe["canvas"])["composition_id"]
                canvas = dict(composition_id=cid)
                blank = Image.open(io.BytesIO(s.call("get_canvas", **canvas))).convert("RGB")
                boxes = []
                for step, (cx, ground) in zip(recipe["steps"][1:], frame["ground"]):
                    replay(s, [step], cid)
                    painted = Image.open(io.BytesIO(s.call("get_canvas", **canvas))).convert("RGB")
                    box = ImageChops.difference(painted, blank).getbbox()
                    assert box and 0 < box[0] < cx < box[2] < w and 0 < box[1] < box[3] < h
                    gap = side*0.15 if step["arguments"]["pose"] == "jump" else 0
                    assert abs(box[3] - (ground-gap)) <= 2, (w, h, box, ground, gap)
                    for a, b, r, d in boxes:
                        assert r < box[0] or a > box[2] or d < box[1] or b > box[3], boxes
                    boxes.append(box)
                    s.call("undo", **canvas)
                assert len(boxes) == len(actions)
    print("Figure: 60 painted extents, mirrors, ground levels and jump clearances OK")


def check_architecture_cases(binary):
    """Recolor only the door, including on the smallest three-storey facade."""
    with tempfile.TemporaryDirectory() as tmp, session(binary) as s:
        s.call("create_project", parent_dir=tmp, project_name="invalid")
        for name, floors in [("architecture", 0), ("architecture", 4), ("landscape", 2)]:
            for tool in ("help", "create_composition"):
                params = dict(starter=name, starter_floors=floors)
                if tool == "create_composition":
                    params["name"] = "invalid"
                assert s.rpc("tools/call", name=tool, arguments=params).get("isError"), params
        assert s.call("get_project_info")["composition_count"] == 0
        for w, h in [(320, 800), (800, 320), (721, 721), (960, 540), (540, 960)]:
            for floors, anchor in enumerate(("left", "center", "right"), 1):
                s.call("create_project", parent_dir=tmp, project_name=f"house-{w}-{h}-{floors}")
                args = dict(starter="architecture", width=w, height=h,
                            starter_floors=floors, starter_anchor=anchor)
                recipe = s.call("help", **args)
                frame = recipe["architecture_layout"]
                assert frame["anchor"] == anchor and frame["starter_floors"] == floors
                cx, ground = frame["doorstep"]
                path = recipe["steps"][1]["arguments"]["commands"][-1]["vertices"]
                start = [p for p in path if p[1] == ground]
                assert len(start) == 2 and math.isclose(sum(x for x, _ in start), 2*cx)
                house = recipe["steps"][-1]["arguments"]["commands"]
                door = next(c for c in house if c.get("fill") == recipe["starter_colors"]["door"])
                x, y, dx, dy = (door[k] for k in ("x", "y", "width", "height"))
                assert math.isclose(x+dx/2, cx) and y+dy <= ground
                images = []
                for color in ("#206D8A", "#D33344"):
                    cid = s.call("create_composition", name=color[1:], **args,
                                 starter_colors={"door": color})["composition_id"]
                    img = Image.open(io.BytesIO(s.call("get_canvas", composition_id=cid))).convert("RGB")
                    assert bytes(img.getpixel((int(cx), int(y+0.75*dy)))) == bytes.fromhex(color[1:])
                    images.append(img)
                diff = ImageChops.difference(*images)
                box = (math.floor(x)-1, math.floor(y)-1, math.ceil(x+dx)+1, math.ceil(y+dy)+1)
                assert diff.crop(box).getbbox()
                diff.paste((0, 0, 0), box)
                assert not diff.getbbox(), (w, h, floors, diff.getbbox())
    print("Architecture: 15 doorway, path and paint comparisons OK")


def check_landscape_cases(binary):
    """Only the sailboat and its reflection move when changing anchors."""
    with tempfile.TemporaryDirectory() as tmp, session(binary) as s:
        s.call("create_project", parent_dir=tmp, project_name="invalid")
        for name, pct in [("landscape", 34), ("landscape", 71), ("game", 55)]:
            args = dict(starter=name, starter_horizon=pct)
            for tool in ("help", "create_composition"):
                params = args if tool == "help" else dict(args, name="invalid")
                assert s.rpc("tools/call", name=tool, arguments=params).get("isError"), params
        assert s.call("get_project_info")["composition_count"] == 0
        for w, h in [(320, 800), (800, 320), (721, 721), (960, 540), (540, 960)]:
            for pct in (35, 70):
                s.call("create_project", parent_dir=tmp, project_name=f"lake-{w}-{h}-{pct}")
                images, boxes = [], []
                for side in ("left", "right"):
                    args = dict(starter="landscape", width=w, height=h,
                                starter_horizon=pct, starter_anchor=side)
                    info = s.call("help", compact=True, **args)
                    frame = info["landscape_layout"]
                    assert frame["horizon_y"] == math.floor(h*pct/100 + 0.5)
                    x, y, bw, bh = frame["boat"]
                    assert 0 < x < x+bw < w and frame["horizon_y"] < y < y+bh < h
                    boxes.append((math.floor(x), math.floor(y), math.ceil(x+bw), math.ceil(y+bh)))
                    cid = s.call("create_composition", name=side, **args)["composition_id"]
                    img = Image.open(io.BytesIO(s.call("get_canvas", composition_id=cid))).convert("RGB")
                    sx, sy, _ = frame["sun"]
                    for key, point in [("sun", (int(sx), int(sy))), ("lake", (w//2, int(frame["horizon_y"])+1))]:
                        assert bytes(img.getpixel(point)) == bytes.fromhex(info["starter_colors"][key][1:])
                    images.append(img)
                diff = ImageChops.difference(*images)
                for box in boxes:
                    assert diff.crop(box).getbbox(), (w, h, pct, box)
                    diff.paste((0, 0, 0), box)
                assert not diff.getbbox(), (w, h, pct, diff.getbbox())
    print("Landscape: 10 horizon and anchor comparisons OK")


def check_game_cases(binary):
    """Moving the sprite changes only the two involved platforms' contents."""
    palette = EDITS["game"]["starter_colors"]
    boots, grass, gem = [tuple(bytes.fromhex(palette[key][1:])) for key in ("boots", "grass", "gem")]
    with tempfile.TemporaryDirectory() as tmp, session(binary) as s:
        schemas = {t["name"]: t["inputSchema"] for t in s.rpc("tools/list")["tools"]}
        for name in ("help", "create_composition"):
            slot = schemas[name]["properties"]["starter_platform"]
            assert (slot["minimum"], slot["maximum"]) == (1, 4)
            assert "starter_platform" not in schemas[name].get("required", [])
        s.call("create_project", parent_dir=tmp, project_name="bad-platform")
        for args in (dict(starter="game", starter_platform=0), dict(starter="game", starter_platform=5),
                     dict(starter="interior", starter_platform=2), dict(width=640, height=480, starter_platform=1)):
            error = s.rpc("tools/call", name="create_composition", arguments=dict(name="invalid", **args))
            assert error.get("isError"), args
        assert s.call("get_project_info")["composition_count"] == 0
        for w, h in [(320, 800), (800, 320), (720, 720), (479, 400), (480, 400), (960, 540)]:
            for index in range(4):
                s.call("create_project", parent_dir=tmp, project_name=f"game-{w}-{h}-{index}")
                args = dict(EDITS["game"], starter="game", width=w, height=h, starter_platform=index+1)
                frame = s.call("help", compact=True, **args)["game_layout"]
                assert frame["starter_platform"] == index+1
                points, p = frame["landings"], frame["pixel"]
                cid = s.call("create_composition", name="level", **args)["composition_id"]
                image = Image.open(io.BytesIO(s.call("get_canvas", composition_id=cid))).convert("RGB")
                for i, (x, y) in enumerate(points):
                    x, y = int(x), int(y)
                    assert image.getpixel((x, y)) == grass
                    if i == index:
                        sign = -1 if frame["climb"] and i == 1 else 1
                        for dx in (-1.5, 4.5):
                            assert image.getpixel((int(x+sign*dx*p), y-1)) == boots
                            assert image.getpixel((int(x+sign*dx*p), y)) == grass
                    else:
                        assert image.getpixel((x, int(y-6.5*p))) == gem
                if index == 0:
                    first = image
                    continue
                diff = ImageChops.difference(first, image)
                for x, y in (points[0], points[index]):
                    box = (round(x-8*p), round(y-16*p), round(x+8*p), int(y))
                    assert diff.crop(box).getbbox()
                    diff.paste((0, 0, 0), box)
                assert not diff.getbbox()
    print("Game: 24 platform contacts, gem positions and local edits OK")


def check_interior_cases(binary):
    """Use an outdoor-only repaint to detect leaks through the frame or the furniture."""
    with tempfile.TemporaryDirectory() as tmp, session(binary) as s:
        for w, h in [(320, 800), (800, 320), (720, 720), (799, 640), (800, 640),
                     (400, 550), (400, 551)]:
            s.call("create_project", parent_dir=tmp, project_name=f"room-{w}-{h}")
            args = dict(starter="interior", width=w, height=h)
            recipe = s.call("help", **args)
            frame = recipe["interior_layout"]
            colors = EDITS["interior"]["starter_colors"]
            outdoors = {k: colors[k] for k in ("sky", "sun", "peaks", "lake", "hills", "pines")}
            def render(name, overrides):
                cid = s.call("create_composition", name=name, **args, starter_colors=overrides)["composition_id"]
                return Image.open(io.BytesIO(s.call("get_canvas", composition_id=cid))).convert("RGB")
            original = render("day", {})
            changed = render("dusk", outdoors)
            diff = ImageChops.difference(original, changed)
            left, top, right, bottom = diff.getbbox()
            x, y, ww, wh = frame["window"]
            assert x-1 <= left < x+2 and y-1 <= top < y+2
            assert x+ww-2 < right <= x+ww+1 and bottom <= y+wh+1
            sx, sy, sw, sh = frame["sofa"]
            # The backrest covers the lower right corner of the view.
            px, py = int(sx + sw*0.33), int(sy + sh*0.08)
            assert x < px < x+ww and y < py < y+wh
            assert diff.getpixel((px, py)) == (0, 0, 0)
            assert original.getpixel((px, py)) == (55, 135, 130)
            for c in recipe["steps"][3]["arguments"]["commands"][:3]:
                assert frame["floor_y"] < c["cy"] < frame["coffee_y"]
                assert 0 < c["cx"]-c["rx"] < c["cx"]+c["rx"] < w
    print("Interior: seven outdoor repaints, backrest occlusion and ground checks OK")


def check_transport_cases(binary):
    """Measure the van against a replay of just its landscape, including road contact."""
    road = tuple(bytes.fromhex(EDITS["transport"]["starter_colors"]["road"][1:]))
    with tempfile.TemporaryDirectory() as tmp, session(binary) as s:
        for w, h in [(960, 540), (720, 720), (540, 960), (320, 800), (800, 320)]:
            centers = []
            for side in ("left", "center", "right"):
                s.call("create_project", parent_dir=tmp, project_name=f"van-{w}-{h}-{side}")
                args = dict(EDITS["transport"], starter="transport", width=w, height=h, starter_anchor=side)
                recipe = s.call("help", **args)
                frame = recipe["transport_layout"]
                x, y, width, _ = frame["vehicle"]
                centers.append(x + width / 2)
                cid = s.call("create_composition", name="van", **args)["composition_id"]
                image = Image.open(io.BytesIO(s.call("get_canvas", composition_id=cid))).convert("RGB")
                if side == "left":
                    landscape = recipe["steps"][0]
                    bg = s.call("create_composition", name="road", **recipe["canvas"])["composition_id"]
                    replay(s, [landscape], bg)
                    bare = Image.open(io.BytesIO(s.call("get_canvas", composition_id=bg))).convert("RGB")
                else:
                    assert recipe["steps"][0] == landscape
                bounds = ImageChops.difference(image, bare).getbbox()
                ground = int(frame["ground_y"])
                shadow = recipe["steps"][1]["arguments"]["commands"][0]
                expected = (shadow["cx"]-shadow["rx"], y, shadow["cx"]+shadow["rx"], ground)
                assert all(abs(a-b) < 2 for a, b in zip(bounds, expected)), (bounds, expected)
                assert all(bare.getpixel((i, int(frame["road_top"])+2)) == road for i in range(w))
                for wheel in recipe["steps"][1]["arguments"]["commands"][-10::5]:
                    col = int(wheel["cx"])
                    assert image.getpixel((col, ground-2)) == tuple(bytes.fromhex(wheel["fill"][1:]))
                    assert image.getpixel((col, ground+2)) == road
            assert centers[0] < centers[1] < centers[2] and math.isclose(centers[1], w/2)
    print("Transport: 15 vehicle bounds, anchor and road contact checks OK")


def check_portrait_cases(binary, output):
    """Check headroom, hem continuity and space for a speaker bio in the actual PNG."""
    colors = EDITS["portrait"]["starter_colors"]
    bg = bytes.fromhex(EDITS["portrait"]["background"][1:])
    shirt = bytes.fromhex(colors["shirt"][1:])
    with tempfile.TemporaryDirectory() as tmp, session(binary) as s:
        for w, h in [(960, 540), (640, 640), (320, 800), (800, 320), (560, 762)]:
            centers = []
            for side in ("left", "center", "right"):
                s.call("create_project", parent_dir=tmp, project_name=f"head-{w}-{h}-{side}")
                args = dict(EDITS["portrait"], starter="portrait", width=w, height=h, starter_anchor=side)
                frame = s.call("help", compact=True, **args)["portrait_layout"]
                centers.append(frame["center_x"])
                cid = s.call("create_composition", name="profile", **args)["composition_id"]
                image = s.call("get_canvas", composition_id=cid)
                rgb = Image.open(io.BytesIO(image)).convert("RGB")
                diff = ImageChops.difference(rgb, Image.new("RGB", rgb.size, tuple(bg)))
                assert abs(diff.getbbox()[1] - frame["head"][1]) < 2
                assert all(bytes(rgb.getpixel((int(frame["center_x"] + dx), h-1))) == shirt
                           for dx in (-0.1*min(w, h), 0.1*min(w, h)))
                box = frame["copy_area"]
                if w <= h or side == "center":
                    assert box is None
                    continue
                x, y, width, height = box
                rect = (int(x), int(y), int(x+width), int(y+height))
                assert not diff.crop(rect).getbbox(), (args, rect)
                if (w, h, side) == (960, 540, "right"):
                    path = Path(__file__).resolve().parents[1] / "docs/examples/portrait-card.json"
                    overlay = json.loads(path.read_text(encoding="utf-8"))
                    s.call("draw", composition_id=cid, **overlay)
                    card = s.call("get_canvas", composition_id=cid)
                    delta = ImageChops.difference(rgb, Image.open(io.BytesIO(card)).convert("RGB"))
                    assert delta.crop(rect).getbbox()
                    delta.paste(0, rect)
                    assert not delta.getbbox()
                    s.call("undo", composition_id=cid, steps=len(overlay["commands"]))
                    assert image == s.call("get_canvas", composition_id=cid)
                    s.call("redo", composition_id=cid, steps=len(overlay["commands"]))
                    assert card == s.call("get_canvas", composition_id=cid)
                    if output:
                        output.mkdir(exist_ok=True, parents=True)
                        (output / "portrait-card.png").write_bytes(card)
            assert centers[1] == w/2 and centers == sorted(centers)
            assert (centers[0] < centers[2]) == (w*760 > h*640)
        try:
            s.call("help", starter="portrait", starter_anchor="up")
        except RuntimeError as exc:
            assert "-32602" in str(exc) and "unknown variant" in str(exc)
        else:
            raise AssertionError("invalid portrait anchor accepted")
        for invalid in ({"starter": "logo", "starter_anchor": "right"},
                        {"starter_anchor": "left", "width": 640, "height": 640}):
            error = s.rpc("tools/call", name="create_composition", arguments=dict(name="bad", **invalid))
            assert error.get("isError"), invalid
        assert s.call("get_project_info")["composition_count"] == 1
    print("Portrait: 15 crops, reserved copy area and editable card OK")


def check_logo_cases(binary, output):
    """Replay the mark, then each line separately to measure actual ink bounds."""
    cases = [
        (960, 540, "南湾", "SOUTH BAY"),
        (540, 960, "南湾海岸湿地候鸟自然观察社", "与飞鸟一起\n看见四季"),
        (640, 640, "Coastal Migratory Bird Observatory", "沿海候鸟研究中心"),
        (560, 400, "海风\n自然学校", "Coastal\nField School"),
        (559, 400, "风", ""),
        (800, 320, "", "MIGRATION"),
        (320, 800, "山海之间\n自然教育", "与飞鸟一起\n看见四季"),
        (640, 640, "", ""),
    ]
    with tempfile.TemporaryDirectory() as tmp, session(binary) as s:
        for i, (w, h, brand, tagline) in enumerate(cases):
            s.call("create_project", parent_dir=tmp, project_name=f"logo{i}")
            args = dict(starter="logo", width=w, height=h, starter_text=dict(name=brand, tagline=tagline))
            for bad in ("A\nB\nC", "W"*140):
                error = s.rpc("tools/call", name="create_composition", arguments=dict(
                    args, name="invalid", starter_text={"name": bad}))
                assert error.get("isError"), bad
            recipe = s.call("help", **args)
            cid = s.call("create_composition", name="full", **args)["composition_id"]
            actual = s.call("get_canvas", composition_id=cid)
            copy = s.call("create_composition", name="replay", **recipe["canvas"])["composition_id"]
            commands = recipe["steps"][0]["arguments"]["commands"]
            mark = [c for c in commands if c["type"] != "text"]
            words = [c for c in commands if c["type"] == "text"]
            assert "".join((brand+tagline).split()) == "".join("".join(c["text"] for c in words).split())
            before = Image.open(io.BytesIO(s.call("get_canvas", composition_id=copy))).convert("RGB")
            boxes = []
            for group in [mark, *([c] for c in words)]:
                s.call("draw", composition_id=copy, commands=group)
                data = s.call("get_canvas", composition_id=copy)
                after = Image.open(io.BytesIO(data)).convert("RGB")
                box = ImageChops.difference(before, after).getbbox()
                assert box and 0 < box[0] < box[2] < w and 0 < box[1] < box[3] < h, (i, box)
                boxes.append(box)
                before = after
            assert data == actual
            horizontal = recipe["logo"]["layout"] == "horizontal"
            axis = 0 if horizontal else 1
            assert all(boxes[0][axis+2] < box[axis] for box in boxes[1:]), boxes
            assert all(a[3] < b[1] for a, b in zip(boxes[1:], boxes[2:])), boxes
            if not words:
                assert recipe["logo"]["layout"] == "icon"
            if output and (not words or brand.startswith("Coastal")):
                output.mkdir(exist_ok=True, parents=True)
                (output / ("logo-long.png" if words else "logo-icon.png")).write_bytes(actual)
    print("Logo: eight layouts with distinct mark and text bounds OK")


def check_education_cases(binary):
    # Render the landscape alone so the arrows cannot hide a misplaced tip.
    for w, h in [(960, 540), (720, 720), (540, 960), (320, 800), (800, 320)]:
        with tempfile.TemporaryDirectory() as tmp, session(binary) as s:
            s.call("create_project", parent_dir=tmp, project_name="plate")
            args = dict(starter="education", width=w, height=h, **EDITS["education"])
            recipe = s.call("help", **args)
            for bad in ["  ", "one\ntwo\nthree", "long" * 100]:
                result = s.rpc("tools/call", name="create_composition", arguments=dict(
                    args, name="invalid", starter_text={"runoff": bad}))
                assert result.get("isError"), bad
            assert s.call("get_project_info")["composition_count"] == 0
            full = s.call("create_composition", name="full", **args)["composition_id"]
            base = s.call("create_composition", name="base", **recipe["canvas"])["composition_id"]
            steps = recipe["steps"]
            commands = steps[0]["arguments"]["commands"]
            cards = [c for c in commands if c.get("fill") == "#FFFFFF"]
            assert len(cards) == 4
            # Keep the cards and their numbers, hide only the four explanations.
            commands[:] = [c for c in commands if not (
                c.get("align") == "left" and c["y"] > cards[0]["y"])]
            marks = steps[-1]["arguments"]["commands"]
            arrows = [c for c in marks if c["type"] == "arrow"]
            del marks[marks.index(arrows[0]):]
            replay(s, steps, base)
            def pixels(cid):
                return Image.open(io.BytesIO(s.call("get_canvas", composition_id=cid))).convert("RGB")
            plain = pixels(base)
            diff = ImageChops.difference(plain, pixels(full))
            colors = args["starter_colors"]
            for arrow, expected in zip(arrows, [args["background"], "#FFFFFF", "#79B8AC", colors["river"]], strict=True):
                point = (int(arrow["x2"]), int(arrow["y2"]))
                assert bytes(plain.getpixel(point)) == bytes.fromhex(expected[1:]), (w, h, point, plain.getpixel(point))
            x, y, width, height = recipe["education"]["diagram"]
            diff.paste(0, (int(x), int(y), math.ceil(x+width), math.ceil(y+height)))
            badges = [c for c in commands if c["type"] == "ellipse"]
            for card, badge in zip(cards, badges, strict=True):
                assert card["x"] >= x + width or card["y"] >= y + height
                box = (math.ceil(badge["cx"]+badge["rx"]), int(card["y"]+1),
                       int(card["x"]+card["width"]-1), int(card["y"]+card["height"]-1))
                assert diff.crop(box).getbbox(), (w, h, box)
                diff.paste(0, box)
            assert not diff.getbbox(), (w, h, diff.getbbox())
    print("Education: arrow endpoints and legend containment on five canvases OK")


def check_layout(binary, name, shape, size, output, large=False):
    """Exercise real grouped commands, including long titles, colors and custom paper."""
    w, h = size
    options = dict(starter=name, **EDITS[name])
    if name == "architecture" and shape == "three":
        options = dict(starter=name, starter_anchor="right", starter_floors=3,
                       starter_colors={"timber": "#327E78", "shade": "#255D62", "door": "#C43F32"})
    if name == "figure" and shape == "six":
        options = dict(starter=name, starter_colors={"coat": "#34588D"},
                       starter_poses=["stand", "wave", "stride", "jump",
                                      {"pose": "stride", "mirror": True},
                                      {"pose": "wave", "mirror": True, "expression": "closed"}])
    if name in ("logo", "product"):
        fixture = Path(__file__).resolve().parents[1] / f"docs/examples/{name}-layout.json"
        options = json.loads(fixture.read_text(encoding="utf-8"))
    if large:
        options.update(resolution=shape, portrait=w < h)
    else:
        options.update(width=w, height=h)
    with tempfile.TemporaryDirectory() as tmp, session(binary) as s:
        recipe = s.call("help", **options)
        compact = s.call("help", compact=True, **options)
        assert "steps" not in compact and compact["canvas"] == recipe["canvas"]
        canvas = recipe["canvas"]
        assert (canvas["width"], canvas["height"]) == size
        commands = recipe["steps"][-1 if name == "map" else 0]["arguments"]["commands"]
        assert all("block" not in c and "slot" not in c for c in commands)
        if name == "figure":
            layout = compact["figure_layout"]
            assert layout == recipe["figure_layout"] and "color_slot" not in json.dumps(recipe["steps"])
            actions = options["starter_poses"]
            actors = recipe["steps"][1:]
            assert len(actors) == len(actions) == len(layout["ground"])
            assert layout["rows"] == math.ceil(len(actions)/layout["columns"])
            for step, action, (x, y) in zip(actors, actions, layout["ground"]):
                if isinstance(action, str):
                    action = {"pose": action}
                actor = step["arguments"]
                assert step["tool"] == "draw_figure" and all(actor[k] == v for k, v in action.items())
                assert actor["color"] == action.get("color", options["starter_colors"]["coat"])
                l, t, r, b = actor["bounds"]
                assert 0 <= l < r <= 100 and 0 <= t < b <= 100
                assert math.isclose((r-l)*w/100, layout["side"])
                assert math.isclose((b-t)*h/100, layout["side"])
                assert math.isclose((l+r)*w/200, x) and t*h/100 < y < b*h/100
        elif name == "architecture":
            frame = compact["architecture_layout"]
            assert frame == recipe["architecture_layout"] and frame["anchor"] == options["starter_anchor"]
            floors = options["starter_floors"]
            assert frame["starter_floors"] == floors and "color_slot" not in json.dumps(recipe["steps"])
            assert commands[0]["rx"] == commands[0]["ry"]
            x, y, bw, bh = frame["cabin"]
            cx, ground = frame["doorstep"]
            assert 0 < x < cx < x+bw < w and y > 0
            assert (cx < w/2) == (frame["anchor"] == "left")
            assert math.isclose(y+bh, ground) and math.isclose(x+bw/2, cx)
            house = recipe["steps"][-1]["arguments"]["commands"]
            colors = {**recipe["starter_colors"], **options["starter_colors"]}
            door = next(c for c in house if c.get("fill") == colors["door"])
            assert math.isclose(door["x"]+door["width"]/2, cx)
            panes = [c for c in house if c.get("fill") == colors["glass"] and c["type"] == "rect"]
            assert len(panes) == 3*floors
            assert sum(math.isclose(c["width"]/c["height"], 44/48) for c in panes) == 3*floors-1
            for c in house:
                if c["type"] == "ellipse":
                    assert c["rx"] == c["ry"]
        elif name == "landscape":
            frame = compact["landscape_layout"]
            assert frame == recipe["landscape_layout"] and frame["anchor"] == "left"
            sun = commands[1]
            assert [sun["cx"], sun["cy"], sun["rx"]] == frame["sun"]
            assert sun["rx"] == sun["ry"] and sun["fill"] == options["starter_colors"]["sun"]
            water = recipe["steps"][2]["arguments"]["commands"][0]
            assert water["y"] == frame["horizon_y"] == math.floor(h*frame["starter_horizon"]/100+0.5)
            assert water["height"] + water["y"] == h and water["width"] == w
            assert "color_slot" not in json.dumps(recipe["steps"])
        elif name == "game":
            frame = compact["game_layout"]
            assert frame == recipe["game_layout"] and frame["starter_platform"] == 2
            assert frame["climb"] == (w < 1.2*h)
            points = frame["landings"]
            assert len(points) == 4 and all(a[1] > b[1] for a, b in zip(points, points[1:]))
            for step in recipe["steps"]:
                for c in step["arguments"]["commands"]:
                    assert "color_slot" not in c
                    if c["type"] == "rect":
                        assert 0 <= c["x"] < c["x"]+c["width"] <= w
                        assert 0 <= c["y"] < c["y"]+c["height"] <= h
        elif name == "interior":
            frame = compact["interior_layout"]
            assert frame == recipe["interior_layout"] and frame["stacked"] == (w < 1.25*h)
            x, y, width, height = frame["sofa"]
            assert math.isclose(2*x+width, w) and math.isclose(width/height, 489/225)
            assert y < frame["floor_y"] < y+height < frame["coffee_y"] < h
            sky = next(c for c in commands if c.get("fill") == options["starter_colors"]["sky"])
            assert [sky[k] for k in ("x", "y", "width", "height")] == frame["window"]
            for step in recipe["steps"]:
                group = step["arguments"]
                for c in group.get("commands", group.get("strokes")):
                    assert "color_slot" not in c
                    for px, py in c.get("points", c.get("vertices", [])):
                        assert 0 <= px <= w and 0 <= py <= h
        elif name == "transport":
            frame = compact["transport_layout"]
            assert frame == recipe["transport_layout"] and frame["anchor"] == "left"
            assert commands[0]["rx"] == commands[0]["ry"]
            assert commands[0]["fill"] == options["starter_colors"]["sun"]
            van = recipe["steps"][1]["arguments"]["commands"]
            tires = [c for c in van if c["type"] == "ellipse" and c["rx"] == c["ry"]]
            assert len(tires) == 10
            for tire in tires[::5]:
                assert tire["cy"] < frame["road_top"] < tire["cy"] + tire["ry"]
                assert math.isclose(tire["cy"] + tire["ry"], frame["ground_y"])
            assert any(c.get("fill") == options["starter_colors"]["body"] for c in van)
        elif name == "portrait":
            frame = compact["portrait_layout"]
            assert frame == recipe["portrait_layout"] and frame["anchor"] == "right"
            assert frame["center_x"] >= w / 2
            x, y, width, height = frame["head"]
            assert 0 < x < x + width < w and 0 < y < y + height < h
            assert math.isclose(width / height, 456 / 535)
            assert commands[0]["rx"] == commands[0]["ry"]
            assert commands[0]["fill"] == options["starter_colors"]["halo"]
            assert all("block" not in cmd for step in recipe["steps"]
                       for field in ("commands", "strokes") for cmd in step["arguments"].get(field, []))
        elif name == "logo":
            assert compact["logo"] == recipe["logo"]
            assert compact["two_line_fields"] == ["name", "tagline"]
            wide = w * 5 >= h * 7
            assert compact["logo"]["layout"] == ("horizontal" if wide else "stacked")
            x, y, width, height = compact["logo"]["icon"]
            assert math.isclose(width / height, 460 / 293)
            sun = next(c for c in commands if c["type"] == "ellipse")
            assert sun["rx"] == sun["ry"] and sun["fill"] == options["starter_colors"]["sun"]
            words = [c for c in commands if c["type"] == "text"]
            assert [c["text"] for c in words] == list(options["starter_text"].values())
            assert all(c["x"] > x + width if wide else c["y"] > y + height for c in words)
        elif name == "education":
            assert compact["education"] == recipe["education"]
            assert recipe["education"]["layout"] == (
                "side" if w >= 1.25*h else "list" if h >= 1.5*w else "grid")
            labels = {c["text"] for c in commands if c["type"] == "text"}
            for key in compact["education"]["labels"]:
                assert set(options["starter_text"][key].splitlines()) <= labels
            commands = recipe["steps"][-1]["arguments"]["commands"]
            arrows = [c for c in commands if c["type"] == "arrow"]
            assert len(arrows) == 4 and all(c["color"] == options["starter_colors"]["ink"] for c in arrows)
        elif name == "product":
            assert compact["two_line_fields"] == ["name", "caption"]
            check_product_steps(commands, options, w, h)
        elif name == "food":
            assert compact["food"] == recipe["food"]
            check_food_steps(recipe, options["starter_toppings"])
            assert {c.get("fill") or c.get("color") for c in commands} >= {
                options["starter_colors"][k] for k in ("broth", "rim", "chopsticks")}
            assert all(c["color"] == options["starter_colors"]["noodles"]
                       for c in recipe["steps"][1]["arguments"]["strokes"])
        elif name == "map":
            assert compact["map"] == recipe["map"]
            check_route_steps(recipe, options["starter_route"])
        elif name == "comic":
            check_comic_steps(recipe, options["starter_text"], w, h)
        elif name == "diagram":
            assert compact["diagram"] == recipe["diagram"]
            check_diagram_steps(recipe, options["starter_steps"])
        elif name == "chart":
            assert compact["chart"] == recipe["chart"]
            assert recipe["chart"]["layout"] == ("columns" if w >= h else "rows")
            check_chart_steps(recipe, options["starter_data"])
            assert [c["fill"] for c in commands if c["type"] == "rect"] == [
                options["starter_colors"][k] for k in ("bars", "negative", "highlight", "bars", "negative")]
        else:
            sun = next(c for c in commands if c["type"] == "ellipse")
            assert sun["rx"] == sun["ry"]
            words = {c["text"]: c for c in commands if c["type"] == "text"}
            labels = options["starter_text"]
            assert all(v in words for k, v in labels.items() if k != "title")
            if name == "poster":
                title = words[labels["title"].splitlines()[1]]
                if w >= 1.25 * h:
                    assert title["align"] == "left" and title["x"] < w / 8
                    assert sun["cx"] - sun["rx"] > w / 2
                else:
                    assert title["align"] == "center" and title["y"] < sun["cy"] - sun["ry"]
                    assert words[labels["date"]]["y"] > sun["cy"] + sun["ry"]
            else:
                card = next(c for c in commands if c.get("fill") == options["starter_colors"]["sky"])
                section = words[labels["section"]]
                button = words[labels["button"]]
                if w >= 0.85 * h:
                    assert section["x"] > card["x"] + card["width"]
                    assert button["x"] >= w / 2 - 0.01
                else:
                    assert section["y"] > card["y"] + card["height"]
                assert button["y"] > words[labels["stop2"]]["y"]
        s.call("create_project", parent_dir=tmp, project_name=name)
        cid = s.call("create_composition", name=shape, **options)["composition_id"]
        actual = s.call("get_canvas", composition_id=cid)
        with Image.open(io.BytesIO(actual)) as image:
            assert image.size == size
            if name in ("diagram", "education"):
                for arrow in (c for c in commands if c["type"] == "arrow"):
                    x, y = (int((arrow[k+"1"]+arrow[k+"2"])/2) for k in ("x", "y"))
                    # Even very small arrows must leave ink in the gutter.
                    assert image.crop((x-1, y-1, x+2, y+2)).getchannel("R").getextrema()[0] < 120
            if name == "chart":
                for bar in (c for c in commands if c["type"] == "rect"):
                    center = (int(bar["x"] + bar["width"]/2), int(bar["y"] + bar["height"]/2))
                    assert bytes(image.getpixel(center)[:3]) == bytes.fromhex(bar["fill"][1:])
        if not large:
            copy = s.call("create_composition", name="copy", **canvas)["composition_id"]
            replay(s, recipe["steps"], copy)
            assert s.call("get_canvas", composition_id=copy) == actual
            s.call("undo", composition_id=cid)
            assert s.call("get_canvas", composition_id=cid) != actual
            s.call("redo", composition_id=cid)
            assert s.call("get_canvas", composition_id=cid) == actual
        s.call("save_project")
        s.check_manifest(Path(tmp) / name)
        s.call("open_project", project_root=str(Path(tmp) / name))
        saved = s.call("export_composition", composition_id=cid, filename="result.png")
        assert Path(saved["path"]).read_bytes() == actual
        if output and shape in {"wide", "square", "tall", "three", "six"}:
            output.mkdir(exist_ok=True, parents=True)
            (output / f"{name}-{shape}.png").write_bytes(actual)
        print(name, shape, size, "OK", flush=True)


def check(binary, name, output):
    with tempfile.TemporaryDirectory() as tmp:
        with session(binary) as s:
            recipe = s.call("help", starter=name)
            settings = recipe["canvas"]
            s.call("create_project", parent_dir=tmp, project_name=name)
            bad = s.rpc("tools/call", name="create_composition",
                        arguments=dict(name="bad", starter=name, resolution="4k",
                                       **({"width": 640} if name in RESPONSIVE else {})))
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
    parser.add_argument("--large", action="store_true", help="also render 2K/4K/8K responsive starters")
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
            assert {"starter_colors", "starter_figures", "starter_text", "starter_data", "width", "height",
                    "resolution", "portrait", "background"} <= schemas[tool]["properties"].keys()
            poses = schemas[tool]["properties"]["starter_poses"]
            assert (poses["minItems"], poses["maxItems"]) == (1, 6)
            floors = schemas[tool]["properties"]["starter_floors"]
            assert (floors["minimum"], floors["maximum"]) == (1, 3)
            horizon = schemas[tool]["properties"]["starter_horizon"]
            assert (horizon["minimum"], horizon["maximum"]) == (35, 70)
            menu = schemas[tool]["properties"]["starter_toppings"]
            assert menu["type"] == "array" and menu["maxItems"] == 6
            assert "starter_toppings" not in schemas[tool].get("required", [])
            route = schemas[tool]["properties"]["starter_route"]
            assert route["type"] == "array" and (route["minItems"], route["maxItems"]) == (2, 32)
            assert "starter_route" not in schemas[tool].get("required", [])
            flow = schemas[tool]["properties"]["starter_steps"]
            assert flow["type"] == "array" and (flow["minItems"], flow["maxItems"]) == (2, 10)
            assert "starter_steps" not in schemas[tool].get("required", [])
            series = schemas[tool]["properties"]["starter_data"]
            assert series["type"] == "array" and (series["minItems"], series["maxItems"]) == (1, 12)
            assert "starter_data" not in schemas[tool].get("required", [])
    check_product_pixels(binary)
    check_food_cases(binary)
    check_figure_cases(binary)
    check_layout(binary, "figure", "six", (900, 720), args.output)
    check_architecture_cases(binary)
    check_layout(binary, "architecture", "three", (960, 640), args.output)
    check_landscape_cases(binary)
    check_game_cases(binary)
    check_interior_cases(binary)
    check_transport_cases(binary)
    check_portrait_cases(binary, args.output)
    check_logo_cases(binary, args.output)
    check_education_cases(binary)
    check_route_cases(binary, args.output)
    check_diagram_cases(binary, args.output)
    check_chart_cases(binary, args.output)
    for name in RESPONSIVE:
        for shape, size in [("wide", (960, 540)), ("square", (720, 720)), ("tall", (540, 960))]:
            check_layout(binary, name, shape, size, args.output)
        # Either side of each layout switch and the two extreme aspect ratios.
        edges = {
            "figure": [(323, 800), (324, 800), (325, 800), (613, 400), (614, 400), (615, 400)],
            "architecture": [(392, 500), (393, 500), (394, 500), (599, 400), (600, 400), (601, 400)],
            "landscape": [(399, 400), (400, 400), (401, 400)],
            "game": [(479, 400), (480, 400), (481, 400), (320, 320), (321, 799)],
            "interior": [(799, 640), (800, 640), (801, 640), (953, 640), (954, 640), (955, 640),
                         (400, 550), (400, 551)],
            "transport": [(879, 600), (880, 600), (881, 600), (400, 626), (400, 630)],
            "portrait": [(639, 760), (640, 760), (560, 760), (560, 761), (560, 762)],
            "logo": [(559, 400), (560, 400)],
            "education": [(499, 400), (500, 400), (400, 599), (400, 600)],
            "product": [(499, 400), (500, 400), (400, 499), (400, 500)],
            "food": [(559, 400), (560, 400), (400, 559), (400, 560)],
            "map": [(849, 640), (850, 640)],
            "diagram": [(400, 400), (400, 401)],
            "chart": [(400, 400), (400, 401)],
            "comic": [(400, 400), (401, 400)],
            "poster": [(499, 400), (500, 400)],
            "ui": [(339, 400), (340, 400), (900, 709), (900, 710)],
        }[name]
        for size in [*edges, (320, 800), (800, 320)]:
            check_layout(binary, name, "edge", size, None)
        if args.large:
            for shape, size in [("2k", (2560, 1440)), ("4k", (2160, 3840)), ("8k", (7680, 4320))]:
                check_layout(binary, name, shape, size, args.output, large=True)
    check_comic_regions(binary)
    check_comic_overlap(binary)
    for name in names:
        check(binary, name, args.output)
    print(len(names), "starter scenes passed")

