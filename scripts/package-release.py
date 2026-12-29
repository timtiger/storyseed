"""Build a platform wheel in isolation and verify its installed MCP launcher.

For a manual release build, set STORYSEED_RELEASE_VERSION to the output of
python scripts/package-release.py --version RUN_NUMBER before invoking Cargo.
"""
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tempfile
import tomllib
import venv


SOURCE = Path(__file__).resolve().parents[1] / "packages/storyseed-python"
BASE_VERSION = tomllib.loads((SOURCE / "pyproject.toml").read_text(encoding="utf-8"))["project"]["version"]


def release_version(number: int) -> str:
    """Use the same workflow-derived version for the native build and both launchers."""
    if number < 1:
        raise ValueError("Expected a positive workflow run number")
    prefix, patch = BASE_VERSION.rsplit(".", 1)
    return f"{prefix}.{int(patch) + number}"


def smoke_test(exe: Path, expected_version: str) -> None:
    """Test the installed entry point without a system encoder or developer DLLs."""
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp).resolve()
        env = {k: v for k, v in os.environ.items() if not k.startswith("STORYSEED_")}
        command = [str(exe.resolve(strict=True))]
        # npm's Unix shim uses /usr/bin/env node. Launch the same script via
        # absolute node so no other programs need to be present on PATH.
        if command[0].endswith(".cjs"):
            command.insert(0, str(Path(shutil.which("node") or "node").resolve(strict=True)))
        env["PATH"] = str(root)
        with subprocess.Popen(command, cwd=root, env=env, stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE) as server:
            seq = 0

            def rpc(method, **params):
                nonlocal seq
                seq += 1
                request = dict(jsonrpc="2.0", method=method, params=params)
                if method != "notifications/initialized":
                    request["id"] = seq
                server.stdin.write(json.dumps(request).encode() + b"\n")
                server.stdin.flush()
                if "id" in request:
                    response = json.loads(server.stdout.readline())
                    if response.get("id") != seq or "error" in response:
                        raise RuntimeError(f"MCP request failed: {method}: {str(response)[:500]}")
                    return response["result"]

            def call(name, /, **arguments):
                result = rpc("tools/call", name=name, arguments=arguments)
                if result.get("isError"):
                    raise RuntimeError(f"{name}: {str(result)[:500]}")
                return json.loads(result["content"][0]["text"])

            try:
                hello = rpc("initialize", protocolVersion="2025-03-26",
                            capabilities={}, clientInfo={"name": "release-check", "version": "1"})
                actual = hello["serverInfo"]["version"]
                if actual != expected_version:
                    raise RuntimeError(f"MCP server version {actual!r} differs from package {expected_version!r}")
                rpc("notifications/initialized")
                if "export_video" not in {t["name"] for t in rpc("tools/list")["tools"]}:
                    raise RuntimeError("Installed server has no video export")
                call("create_project", parent_dir=str(root), project_name="offline")
                cid = call("create_composition", name="shot", width=320, height=320)["composition_id"]
                call("set_timeline", composition_id=cid, timeline={
                    "fps": 24, "frames": 3, "actors": [{
                        "id": "guest", "x": 50, "ground": 90, "height": 70,
                        "actions": [{"kind": "blink", "start": 1, "end": 2}]
                    }]
                })
                result = call("export_video", composition_id=cid, filename="offline.mp4")
                data = (root / "offline/exports/offline.mp4").read_bytes()
                if (result.get("encoder") != "openh264" or result["frames"] != 3
                        or len(data) != result["bytes"] or data[4:8] != b"ftyp"
                        or b"avcC" not in data or b"moov" not in data):
                    raise RuntimeError("Invalid offline MP4 export")
                print(f"Native animation exported {len(data)} bytes without system FFmpeg")
                # Exercise the installed media dependency with no PATH fallback.
                import wave
                with wave.open(str(root / "test.wav"), "wb") as wav:
                    wav.setparams((1, 2, 48000, 0, "NONE", ""))
                    wav.writeframes(bytes(12000))
                asset = call("import_asset", path=str(root / "test.wav"))
                draft = call("set_edit", revision=0, edit={
                    "clips": [{"source": "exports/offline.mp4"}],
                    "audio": {"source": asset["asset_id"]}, "size": [320, 320],
                })
                for name, magic in [("sound.mp4", b"mp4a"), ("converted.webm", b"V_VP9")]:
                    call("export_edit", revision=draft["revision"], filename=name)
                    if magic not in (root / "offline/exports" / name).read_bytes():
                        raise RuntimeError(f"Installed media processing failed for {name}")
                print("Installed offline media mix and conversion passed")
                call("export_composition", composition_id=cid, filename="still.png")
                draft = call("set_edit", revision=draft["revision"], edit={
                    "clips": [{"source": "exports/still.png", "end": 0.5}] * 2,
                    "crossfade": 0.2, "size": [320, 320],
                    "tracks": [{"source": asset["asset_id"], "delay": delay} for delay in (0, 0.4)],
                    "captions": [{"start": 0, "end": 0.8, "text": "你好 StorySeed"}],
                })
                cut = call("export_edit", revision=draft["revision"], filename="captions.mp4")
                if cut["frames"] != 24 or b"mp4a" not in (root / "offline/exports/captions.mp4").read_bytes():
                    raise RuntimeError("Installed transition or soundtrack check failed")
                print("Installed crossfade, Chinese caption and two tracks passed")
                server.stdin.close()
                if server.wait(timeout=10):
                    raise RuntimeError("MCP server shutdown failed")
            finally:
                if server.poll() is None:
                    server.kill()



def build(binary: Path, output: Path, number: int) -> None:
    platform_tag = {
        ("Windows", "amd64"): "win_amd64",
        ("Linux", "x86_64"): "manylinux_2_39_x86_64",
        ("Darwin", "arm64"): "macosx_11_0_arm64",
    }[platform.system(), platform.machine().lower()]
    binary = binary.resolve(strict=True)
    output = output.resolve()
    version = release_version(number)
    with tempfile.TemporaryDirectory() as temp:
        root = Path(temp).resolve(strict=True)
        pkg = root / "package"
        shutil.copytree(SOURCE, pkg, ignore=shutil.ignore_patterns(
            "dist", "build", "*.egg-info", "__pycache__", "bin", ".venv"))
        meta = pkg / "pyproject.toml"
        for file in (meta, pkg / "src/storyseed_launcher/__init__.py"):
            text = file.read_text(encoding="utf-8")
            if text.count(f'"{BASE_VERSION}"') != 1:
                raise ValueError(f"Unexpected version in {file}")
            file.write_text(text.replace(f'"{BASE_VERSION}"', f'"{version}"'), encoding="utf-8")

        env = dict(os.environ, STORYSEED_PACKAGE_BINARY=str(binary), STORYSEED_PLAT_NAME=platform_tag)
        subprocess.run([sys.executable, "-m", "build", "--wheel", str(pkg)], env=env, check=True)
        wheel = pkg / "dist" / f"storyseed-{version}-py3-none-{platform_tag}.whl"
        subprocess.run([sys.executable, "-m", "twine", "check", "--strict", str(wheel)], check=True)
        venv.create(root / "install", with_pip=True)
        tools = root / "install" / ("Scripts" if os.name == "nt" else "bin")
        pip = [str(tools / "python"), "-m", "pip"]
        subprocess.run([*pip, "download", "--only-binary=:all:", "-d", str(root / "deps"), str(wheel)], check=True)
        subprocess.run([*pip, "install", "--no-index", "--find-links", str(root / "deps"), str(wheel)], check=True)
        launcher = tools / ("storyseed.exe" if os.name == "nt" else "storyseed")
        os.environ.pop("STORYSEED_BIN", None)
        info = json.loads(subprocess.check_output([str(launcher), "--launcher-diagnostics"]))
        installed = Path(info["binary_path"]).resolve(strict=True)
        if info["launcher_version"] != version or not installed.is_relative_to(root / "install"):
            raise RuntimeError("Wrong launcher or binary location")
        if hashlib.sha256(installed.read_bytes()).digest() != hashlib.sha256(binary.read_bytes()).digest():
            raise RuntimeError("Bundled binary does not match release build")
        if not (installed.parent.parent / "VIDEO-LICENSES.txt").is_file():
            raise RuntimeError("Missing packaged video notices")
        smoke_test(launcher, version)
        output.mkdir(parents=True, exist_ok=True)
        shutil.copy2(wheel, output)


if __name__ == "__main__":
    if sys.argv[1] == "--version":
        # Keep Windows CRLF out of the Bash command substitution used in CI.
        sys.stdout.write(release_version(int(sys.argv[2])))
    else:
        build(Path(sys.argv[1]), Path(sys.argv[2]), int(sys.argv[3]))
