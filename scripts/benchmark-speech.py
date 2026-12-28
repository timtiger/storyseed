"""Run with the voice environment's Python. On Windows install psutil for peak RSS."""
import argparse
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile


def benchmark(engine, home, destination):
    # Measure inside the isolated worker. A Windows venv launcher can have
    # a much smaller working set than the process that actually loads Torch.
    voice = "3" if engine == "kokoro" else "vivian"
    line = {"voice": voice, "text": "嗨，窗边的小伙伴！猜猜看，谁会先跳起来？"}
    batch = json.dumps({"engine": engine, "lines": [line, line]}).encode()
    with tempfile.TemporaryDirectory() as temp:
        subprocess.run(
            [sys.executable, "-I", "-X", "utf8", str(Path(__file__).resolve()), "--worker"],
            input=batch, cwd=temp, check=True, env=dict(
                os.environ, STORYSEED_VOICE_HOME=str(home), HF_HOME=str(home / "hf_cache")
            ),
        )
        report = json.loads((Path(temp) / "report.json").read_text(encoding="utf8"))
        report["peak_rss"] = int((Path(temp) / "peak").read_text())
        print(engine, report)
        destination.mkdir(parents=True, exist_ok=True)
        with (destination / f"{engine}.json").open("x", encoding="utf8") as result:
            result.write(json.dumps(report))
        with (destination / f"{engine}.wav").open("xb") as wav:
            wav.write((Path(temp) / "0.wav").read_bytes())


def measure():
    destination = Path.cwd()
    worker = Path(__file__).resolve().parents[1] / "crates/storyseed-mcp/src/speech.py"
    runpy.run_path(str(worker), run_name="__main__")
    if os.name == "nt":
        import psutil
        peak = psutil.Process().memory_info().peak_wset
    else:
        import resource
        peak = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
        if sys.platform != "darwin":
            peak *= 1024
    (destination / "peak").write_text(str(peak))


if __name__ == "__main__":
    if sys.argv[1:] == ["--worker"]:
        measure()
    else:
        parser = argparse.ArgumentParser()
        parser.add_argument("engine", choices=["kokoro", "qwen", "qwen17"])
        parser.add_argument("--home", type=Path, default=Path.home() / ".storyseed" / "voices")
        parser.add_argument("--out", type=Path, required=True)
        args = parser.parse_args()
        benchmark(args.engine, args.home.resolve(), args.out)
