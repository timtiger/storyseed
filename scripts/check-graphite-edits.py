"""Time local pencil edits through stdio MCP. Requires Pillow and psutil."""
import argparse
import hashlib
import json
from pathlib import Path
import runpy
from statistics import median
import tempfile
from time import perf_counter

import psutil

Server = runpy.run_path(str(Path(__file__).with_name("test-figure-mcp.py")))["Server"]


def exercise(binary, size, count):
    server = Server(binary)
    proc = psutil.Process(server.proc.pid)
    try:
        server.rpc("initialize", protocolVersion="2025-06-18", capabilities={},
                   clientInfo=dict(name="graphite-edits", version="1"))
        server.rpc("notifications/initialized")
        with tempfile.TemporaryDirectory() as directory:
            server.call("create_project", project_name="edits", parent_dir=directory)
            page = server.call("create_composition", name="study", resolution=size,
                               background="#ffffff")
            cid = dict(composition_id=page["composition_id"])
            elapsed = []

            def timed(name, **args):
                start = perf_counter()
                response = server.call(name, **cid, **args)
                return (perf_counter() - start) * 1000, response

            def add(i):
                x = 100 + 27 * (i % 55)
                y = 40 + 145 * (i // 55 % 6)
                stroke = dict(brush="graphite", grade="4b", tip="fine", paper="sketch",
                              touch="gesture", width=9, points=[[x, y+125], [x+30, y+50], [x+80, y]])
                return timed("draw_curves", strokes=[stroke], units="px")[0]

            add(0)  # allocate paper before timing
            start_rss = proc.memory_info().rss
            for i in range(1, count+1):
                elapsed.append(add(i))
            growth = (proc.memory_info().rss - start_rss) / 2**20
            preview, expected = timed("get_canvas", max_edge=640)
            undo, _ = timed("undo", steps=5)
            assert timed("get_canvas", max_edge=640)[1] != expected
            redo, _ = timed("redo", steps=5)
            assert timed("get_canvas", max_edge=640)[1] == expected
            start = perf_counter()
            server.call("save_project")
            save = (perf_counter() - start) * 1000
            _, export = timed("export_composition", filename="native.png", supersampling=1)
            digest = hashlib.sha256(Path(export["path"]).read_bytes()).hexdigest()
            server.call("open_project", project_root=str(Path(directory) / "edits"))
            assert timed("get_canvas", max_edge=640)[1] == expected
            info = server.call("get_composition_info", **cid)
            assert info["command_count"] == count + 1
            stats = dict(append=median(elapsed), first5=median(elapsed[:5]), last5=median(elapsed[-5:]),
                         preview=preview, undo5=undo, redo5=redo, save=save, rss_delta_mib=growth)
            return dict(size=size, count=count, sha256=digest,
                        preview_sha256=hashlib.sha256(expected).hexdigest(),
                        **{k: round(v, 3) for k, v in stats.items()})
    finally:
        server.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--compare", type=Path, help="Previous build, require identical native PNG")
    opts = parser.parse_args()
    if not __debug__:
        parser.error("assertions must be enabled")
    for size, count in [("2k", 160), ("4k", 24), ("8k", 24)]:
        for binary in [opts.compare, opts.binary]:
            if binary:
                result = exercise(binary.resolve(), size, count)
                print(json.dumps(dict(binary=binary.name, **result)), flush=True)
                if binary == opts.compare:
                    before = result
                elif opts.compare:
                    assert before["sha256"] == result["sha256"], "render changed"
                    assert before["preview_sha256"] == result["preview_sha256"], "preview changed"
