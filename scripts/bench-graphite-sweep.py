"""Compare two local MCP builds on broad strokes. Use identical inputs and verify RGBA."""
import argparse
import hashlib
import io
from pathlib import Path
import runpy
from statistics import median
import tempfile
from time import perf_counter

from PIL import Image

lift = runpy.run_path(str(Path(__file__).with_name("check-graphite-lift.py")))
Server = lift["study"]["resolution"]["Server"]


def turns():
    paths = [
        [(24, 42), (23, 328), (150, 400), (120, 31)],
        [(250, 424), (492, 50), (215, 435), (249, 54)],
        [(780, 401), (711, 115), (521, 27), (600, 487)],
        [(996, 9), (998, 498), (982, 17), (777, 497)],
    ]
    return [dict(brush="graphite", grade="4b", paper="layered", tip=tip, width=92,
                 points=path, pressure=[0.72, 1, 0.2, 0.83], curve="natural")
            for tip, path in zip(("point", "flat", "side", "fine"), paths)]


def run(binary, tmp, dims, strokes):
    server = Server(binary.resolve())
    try:
        server.rpc("initialize", protocolVersion="2025-06-18", capabilities={},
                   clientInfo=dict(name="sweep", version="1"))
        server.rpc("notifications/initialized")
        server.call("create_project", project_name="sweep", parent_dir=tmp)
        page = server.call("create_composition", name="test", width=dims[0], height=dims[1],
                           background="#ffffff")
        cid = dict(composition_id=page["composition_id"])
        start = perf_counter()
        server.call("draw_curves", **cid, units="px", strokes=strokes)
        elapsed = perf_counter() - start
        png = server.call("get_canvas", **cid)
        pixels = Image.open(io.BytesIO(png)).convert("RGBA")
        digest = hashlib.sha256(pixels.tobytes()).hexdigest()
        print(binary.name, dims, round(elapsed, 3), digest[:16], flush=True)
        return elapsed, digest
    finally:
        server.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path, nargs=2)
    parser.add_argument("--rounds", type=int, default=3)
    parser.add_argument("--width", type=int, choices=[960, 2560, 3840, 7680], default=7680)
    args = parser.parse_args()
    dims, strokes, _ = lift["swatches"](args.width, True)
    for size, marks in [((1024, 512), turns()), (dims, strokes)]:
        times = [[], []]
        hashes = set()
        for i in range(args.rounds):
            for j in (i % 2, 1 - i % 2):
                with tempfile.TemporaryDirectory() as tmp:
                    seconds, digest = run(args.binary[j], tmp, size, marks)
                times[j].append(seconds)
                hashes.add(digest)
                if len(hashes) != 1:
                    raise ValueError(f"pixel mismatch at {size}")
        print("medians", [round(median(t), 3) for t in times])
