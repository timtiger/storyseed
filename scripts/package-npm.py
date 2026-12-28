"""Assemble an npm package from the three verified wheels for one release."""
import json
from pathlib import Path
import re
import shutil
import sys
from zipfile import ZipFile


TARGETS = {
    "win_amd64": "windows-x64.exe",
    "manylinux_2_39_x86_64": "linux-x64",
    "macosx_11_0_arm64": "macos-arm64",
}


def assemble(source: Path, dest: Path) -> None:
    wheels = sorted(source.glob("*.whl"))
    if len(wheels) != len(TARGETS):
        raise ValueError("Expected three wheels")
    version = wheels[0].name.split("-")[1]
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version):
        raise ValueError("Invalid version")
    engines = {}
    notices = set()
    for tag, filename in TARGETS.items():
        wheel = source / f"storyseed-{version}-py3-none-{tag}.whl"
        if wheel not in wheels:
            raise ValueError(f"Missing {wheel.name}")
        name = "storyseed.exe" if filename.endswith(".exe") else "storyseed"
        with ZipFile(wheel) as archive:
            notices.add(archive.read(
                f"storyseed-{version}.data/purelib/storyseed_launcher/VIDEO-LICENSES.txt"
            ).replace(b"\r\n", b"\n"))
            engines[filename] = archive.read(
                f"storyseed-{version}.data/purelib/storyseed_launcher/bin/{name}"
            )
    if len(notices) != 1 or not next(iter(notices)).strip():
        raise ValueError("Video component notices must match across platforms")
    template = Path(__file__).resolve().parents[1] / "packages/storyseed-npm"
    manifest = json.loads((template / "package.json").read_text(encoding="utf-8"))
    manifest.pop("private")
    manifest["version"] = version
    dest.mkdir(parents=True, exist_ok=False)
    (dest / "bin").mkdir()
    (dest / "VIDEO-LICENSES.txt").write_bytes(notices.pop())
    for filename, data in engines.items():
        engine = dest / "bin" / filename
        engine.write_bytes(data)
        engine.chmod(0o755)
    shutil.copyfile(template / "README.md", dest / "README.md")
    cli = dest / "cli.cjs"
    cli.write_text((template / cli.name).read_text(encoding="utf-8"), newline="\n", encoding="utf-8")
    cli.chmod(0o755)
    (dest / "package.json").write_text(json.dumps(manifest, indent=2), encoding="utf-8")


if __name__ == "__main__":
    assemble(Path(sys.argv[1]), Path(sys.argv[2]))
