from __future__ import annotations

import os
import json
import subprocess
import sys
from pathlib import Path

from . import __version__


ENV_RUNTIME_BINARY = "STORYSEED_BIN"


def _packaged_binary_path() -> Path:
    binary_name = "storyseed.exe" if os.name == "nt" else "storyseed"
    return Path(__file__).resolve().parent / "bin" / binary_name


def resolve_binary() -> Path:
    override = os.environ.get(ENV_RUNTIME_BINARY)
    candidates = [Path(override)] if override else []
    candidates.append(_packaged_binary_path())
    for candidate in candidates:
        if candidate.exists() and candidate.is_file():
            if Path(sys.argv[0]).is_file() and candidate.samefile(sys.argv[0]):
                raise SystemExit(f"{ENV_RUNTIME_BINARY} must point to the native engine, not the launcher.")
            return candidate
    checked = "\n".join(f"- {path}" for path in candidates)
    raise SystemExit(
        "StorySeed binary not found.\n"
        f"Set {ENV_RUNTIME_BINARY} to a valid storyseed binary, or reinstall the package.\n"
        f"Checked:\n{checked}"
    )


def _diagnostics() -> dict[str, object]:
    override = os.environ.get(ENV_RUNTIME_BINARY)
    binary = resolve_binary()
    return {
        "launcher_version": __version__,
        "binary_path": str(binary),
        "binary_exists": binary.exists(),
        "runtime_override": override,
        "platform": sys.platform,
    }


def main() -> int:
    if len(sys.argv) >= 2 and sys.argv[1] == "--print-binary-path":
        print(resolve_binary())
        return 0

    if len(sys.argv) >= 2 and sys.argv[1] == "--launcher-diagnostics":
        print(json.dumps(_diagnostics(), indent=2))
        return 0

    binary = resolve_binary()
    env = os.environ.copy()
    if sys.argv[1:3] == ["voices", "install"] and sys.version_info >= (3, 12):
        env.setdefault("STORYSEED_SETUP_PYTHON", sys.executable)
    if not env.get("STORYSEED_FFMPEG"):
        # Only use the installed distribution, never download or probe PATH here.
        from importlib.util import find_spec
        package = find_spec("imageio_ffmpeg")
        if package and package.origin:
            folder = Path(package.origin).parent / "binaries"
            for program in folder.glob("ffmpeg-*"):
                if program.is_file() and os.access(program, os.X_OK):
                    env["STORYSEED_FFMPEG"] = str(program)
                    break
    completed = subprocess.run([str(binary), *sys.argv[1:]], check=False, env=env)
    return int(completed.returncode)


if __name__ == "__main__":
    raise SystemExit(main())
