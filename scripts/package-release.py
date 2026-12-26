"""Build a platform wheel in isolation and verify its installed MCP launcher."""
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


def smoke_test(exe: Path) -> None:
    messages = [
        {"jsonrpc": "2.0", "id": 1, "method": "initialize",
         "params": {"protocolVersion": "2025-03-26", "capabilities": {},
                    "clientInfo": {"name": "release-check", "version": "1"}}},
        {"jsonrpc": "2.0", "method": "notifications/initialized"},
        {"jsonrpc": "2.0", "id": 2, "method": "tools/list"},
    ]
    with subprocess.Popen([str(exe.resolve())], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE) as server:
        try:
            for message in messages:
                server.stdin.write(json.dumps(message).encode() + b"\n")
                server.stdin.flush()
                if "id" in message:
                    reply = json.loads(server.stdout.readline())
                    if reply.get("id") != message["id"] or "error" in reply:
                        raise RuntimeError(f"MCP request failed: {message['method']}")
            if not reply["result"]["tools"]:
                raise RuntimeError("MCP tools/list returned no tools")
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
    source = Path(__file__).resolve().parents[1] / "packages/storyseed-python"
    binary = binary.resolve(strict=True)
    output = output.resolve()
    if number < 1:
        raise ValueError("Expected a positive workflow run number")
    with tempfile.TemporaryDirectory() as temp:
        root = Path(temp).resolve(strict=True)
        pkg = root / "package"
        shutil.copytree(source, pkg, ignore=shutil.ignore_patterns(
            "dist", "build", "*.egg-info", "__pycache__", "bin", ".venv"))
        meta = pkg / "pyproject.toml"
        text = meta.read_text(encoding="utf-8")
        base = tomllib.loads(text)["project"]["version"]
        prefix, patch = base.rsplit(".", 1)
        version = f"{prefix}.{int(patch) + number}"
        for file in (meta, pkg / "src/storyseed_launcher/__init__.py"):
            text = file.read_text(encoding="utf-8")
            if text.count(f'"{base}"') != 1:
                raise ValueError(f"Unexpected version in {file}")
            file.write_text(text.replace(f'"{base}"', f'"{version}"'), encoding="utf-8")

        env = dict(os.environ, STORYSEED_PACKAGE_BINARY=str(binary), STORYSEED_PLAT_NAME=platform_tag)
        subprocess.run([sys.executable, "-m", "build", "--wheel", str(pkg)], env=env, check=True)
        wheel = pkg / "dist" / f"storyseed-{version}-py3-none-{platform_tag}.whl"
        subprocess.run([sys.executable, "-m", "twine", "check", "--strict", str(wheel)], check=True)
        venv.create(root / "install", with_pip=True)
        tools = root / "install" / ("Scripts" if os.name == "nt" else "bin")
        subprocess.run([str(tools / "python"), "-m", "pip", "install", "--no-index", str(wheel)], check=True)
        launcher = tools / ("storyseed.exe" if os.name == "nt" else "storyseed")
        os.environ.pop("STORYSEED_BIN", None)
        info = json.loads(subprocess.check_output([str(launcher), "--launcher-diagnostics"]))
        installed = Path(info["binary_path"]).resolve(strict=True)
        if info["launcher_version"] != version or not installed.is_relative_to(root / "install"):
            raise RuntimeError("Wrong launcher or binary location")
        if hashlib.sha256(installed.read_bytes()).digest() != hashlib.sha256(binary.read_bytes()).digest():
            raise RuntimeError("Bundled binary does not match release build")
        smoke_test(launcher)
        output.mkdir(parents=True, exist_ok=True)
        shutil.copy2(wheel, output)


if __name__ == "__main__":
    build(Path(sys.argv[1]), Path(sys.argv[2]), int(sys.argv[3]))
