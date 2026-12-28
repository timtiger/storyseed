"""Build the self-contained listening sheet for the 36-take summit example."""
import argparse
import base64
from collections import defaultdict
import json
from pathlib import Path
import random
import statistics
import wave


def data(path):
    return base64.b64encode(path.read_bytes()).decode("ascii")


def recording(root, asset):
    path = (root / asset["stored_relative_path"]).resolve(strict=True)
    if path.parent != root / "assets" or path.suffix.lower() != ".wav":
        raise ValueError("Expected a WAV inside the project assets folder")
    with wave.open(str(path), "rb") as wav:
        if wav.getsampwidth() != 2 or wav.getnchannels() != 1:
            raise ValueError("Expected a mono 16-bit recording")
        size = wav.getnframes()
        rate = wav.getframerate()
        if not 8000 <= rate <= 48000 or not rate / 10 <= size <= 30 * rate:
            raise ValueError("Invalid speech duration or sample rate")
        samples = memoryview(wav.readframes(size)).cast("h")
        levels = []
        for i in range(72):
            chunk = samples[size*i//72:size*(i+1)//72]
            levels.append(statistics.fmean(v*v for v in chunk)**.5)
        peak = max(levels) or 1
        levels = [max(2, round(36*(v/peak)**.62)) for v in levels]
    return dict(src=asset["asset_id"], seed=asset["speech"].get("seed", 42),
                levels=levels, duration=size/rate, wav=data(path))


def build(root):
    project = json.loads((root / "project.storyseed").read_bytes())
    edit = project["edit"]["edit"]
    catalog = defaultdict(list)
    for asset in project["assets"]:
        if speech := asset.get("speech"):
            catalog[speech["text"]].append(asset)
    # Keep the blind A/B/C order stable across reopens.
    rng = random.Random(705)
    lines = []
    for i, scene in enumerate(project["compositions"]):
        if edit["clips"][i]["shot"] != scene["composition_id"]:
            raise ValueError("Use the original six shots in order")
        for cue in scene["timeline"]["dialogue"]:
            caption = edit["captions"][len(lines)]
            src = cue["source"]
            takes = catalog[caption["text"]]
            if len(takes) != 3 or sum(a["asset_id"] == src for a in takes) != 1:
                raise ValueError("Expected the summit project with three takes per line")
            versions = [recording(root, a) for a in takes]
            rng.shuffle(versions)
            actor = cue["character"]
            lines.append(dict(scene=scene["name"], number=i+1,
                              role={"bean": "豆豆", "pine": "姐姐"}[actor],
                              character=actor, text=caption["text"], start=caption["start"],
                              end=caption["end"], current=src, takes=versions))
    if len(lines) != 12 or len(project["compositions"]) != 6:
        raise ValueError("Expected the 12-line summit example")
    page = Path(__file__).with_suffix(".template.html").read_text(encoding="utf-8")
    movie = (root / "exports/summit.mp4").resolve(strict=True)
    poster = (root / "exports/summit.png").resolve(strict=True)
    if movie.parent != root / "exports" or poster.parent != movie.parent:
        raise ValueError("Expected an MP4 and poster inside exports")
    page = page.replace("POSTERDATA", data(poster)).replace("MOVIEDATA", data(movie))
    # Text is inserted as data, and rendered with textContent in the page.
    script_data = json.dumps(lines, ensure_ascii=False, separators=(",", ":")).replace("<", r"\u003c")
    return page.replace("LINEDATA", script_data)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("project", type=Path, help="Summit project with all 36 recordings and exports")
    parser.add_argument("output", type=Path, help="New standalone HTML file")
    args = parser.parse_args()
    html = build(args.project.resolve())
    with args.output.open("x", encoding="utf-8") as out:
        out.write(html)
    print(args.output)
