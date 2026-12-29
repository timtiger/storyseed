"""Recover historical documentation PNGs from a full clone without a network request."""
from pathlib import Path
import io
import tarfile
import subprocess
BASE = "2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8"
def archived():
    paths = subprocess.check_output(["git","ls-tree","-r","--name-only",BASE,"docs/examples"]).decode().splitlines()
    for path in map(Path, paths):
        if path.suffix != ".png":
            continue
        if (path.name.startswith("graphite-") and not path.name.startswith("graphite-stump-")) or (path.parent.name == "starters" and "-" in path.name):
            yield path

if __name__ == "__main__":
    import os
    os.chdir(Path(__file__).resolve().parents[1])
    if subprocess.run(["git","cat-file","-e",BASE+"^{tree}"],stderr=subprocess.DEVNULL).returncode:
        raise SystemExit("Missing archive history. Fetch the full main branch first (git fetch --unshallow).")

    pending = {path.as_posix(): path for path in archived() if not path.exists()}
    if pending:
        data = subprocess.check_output(["git", "archive", "--format=tar", BASE, "--", *pending])
        with tarfile.open(fileobj=io.BytesIO(data)) as archive:
            for name, path in pending.items():
                path.parent.mkdir(parents=True, exist_ok=True)
                with archive.extractfile(name) as source, path.open("xb") as target:
                    target.write(source.read())
    print(f"Restored {len(pending)} archived previews. Existing files were left intact.")
