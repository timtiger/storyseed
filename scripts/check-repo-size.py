"""Check staged blobs locally, or the HEAD tree against a CI base commit."""
import subprocess
import sys

MIB = 1024 * 1024
# Reviewed exceptions are pinned to both path and exact blob ID.
APPROVED = set()


def git(*args):
    return subprocess.check_output(["git", *args])


def main():
    base = sys.argv[1] if len(sys.argv) > 1 else None
    tree = "HEAD" if base else git("write-tree").decode().strip()
    if base and not base.strip("0"):
        base = None
    if not base:
        head = subprocess.run(["git", "rev-parse", "--verify", "--quiet", "HEAD"],
                              capture_output=True)
        base = head.stdout.decode().strip() if not head.returncode and tree != "HEAD" else None
    changed = None
    if base:
        changed = set(git("diff", "--no-renames", "--name-only", "-z", base, tree).split(b"\0"))
    total = 0
    failed = False
    for entry in git("ls-tree", "-rlz", tree).split(b"\0"):
        if not entry:
            continue
        info, path = entry.split(b"\t", 1)
        _, kind, oid, size = info.split()
        if kind != b"blob":
            continue
        size = int(size)
        total += size
        if (changed is not None and path not in changed) or size <= MIB:
            continue
        key = (path.decode("utf-8", "replace"), oid.decode())
        blocked = size > 5 * MIB and key not in APPROVED
        print("ERROR" if blocked else "WARNING", f"{size / MIB:.2f} MiB", ascii(key))
        failed |= blocked
    if total > 15 * MIB:
        print(f"WARNING tree is {total / MIB:.2f} MiB. Review generated assets.")
    if failed:
        print("Move generated files to output/ or request review of the exact blob.")
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
