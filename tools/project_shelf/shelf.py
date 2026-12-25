"""Local, append-only snapshots of saved StorySeed projects. Python 3.10+."""
import argparse
import base64
from contextlib import contextmanager
from datetime import datetime, timezone
import hashlib
import html
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import uuid


@contextmanager
def engine(binary):
    with subprocess.Popen([binary], stdin=subprocess.PIPE, stdout=subprocess.PIPE) as proc:
        seq = 0

        def rpc(method, params):
            nonlocal seq
            seq += 1
            req = dict(jsonrpc="2.0", method=method, params=params)
            if method.startswith("notifications/"):
                proc.stdin.write(json.dumps(req).encode() + b"\n")
                proc.stdin.flush()
                return
            req["id"] = seq
            proc.stdin.write(json.dumps(req).encode() + b"\n")
            proc.stdin.flush()
            for line in proc.stdout:
                msg = json.loads(line)
                if msg.get("id") != seq:
                    continue
                if "error" in msg:
                    raise ValueError(msg["error"])
                return msg["result"]
            raise RuntimeError("StorySeed closed the connection")

        def call(tool, **args):
            result = rpc("tools/call", dict(name=tool, arguments=args))
            if result.get("isError"):
                raise ValueError(str(result["content"])[:400])
            for item in result["content"]:
                if item["type"] == "image":
                    return base64.b64decode(item["data"], validate=True)
            return json.loads(result["content"][0]["text"])

        rpc("initialize", dict(protocolVersion="2025-03-26", capabilities={},
                               clientInfo=dict(name="project-shelf", version="1")))
        rpc("notifications/initialized", {})
        yield call


def digest(path):
    h = hashlib.sha256()
    with path.open("rb") as f:
        for block in iter(lambda: f.read(1024 * 1024), b""):
            h.update(block)
    return h.hexdigest()


def regular(path):
    if path.is_symlink() or getattr(path.lstat(), "st_file_attributes", 0) & 1024:
        raise ValueError(f"Linked path not supported: {path}")
    return path


def inventory(root):
    files = {"project.storyseed": digest(regular(root / "project.storyseed"))}

    def visit(folder):
        for item in regular(folder).iterdir():
            if regular(item).is_dir():
                visit(item)
            elif item.is_file():
                files[item.relative_to(root).as_posix()] = digest(item)
            else:
                raise ValueError(f"Unsupported asset: {item}")

    visit(root / "assets")
    return files


def copy_project(src, dst, expected):
    if inventory(src) != expected:
        raise ValueError("Source changed or snapshot damaged")
    dst.mkdir()
    (dst / "exports").mkdir()
    shutil.copyfile(src / "project.storyseed", dst / "project.storyseed")
    shutil.copytree(src / "assets", dst / "assets", symlinks=True)
    if inventory(dst) != expected or inventory(src) != expected:
        raise ValueError("Project changed while copying")


def entry(shelf, key):
    if not re.fullmatch("[0-9a-f]{16}", key):
        raise ValueError("Invalid snapshot ID")
    folder = regular(shelf / key)
    meta = json.loads(regular(folder / "record.json").read_text(encoding="utf8"))
    if meta["version"] != 1 or meta["id"] != key:
        raise ValueError("Unexpected snapshot version or ID")
    return meta


def checkout(shelf, key, destination):
    meta = entry(shelf, key)
    destination = destination.absolute()
    if destination.exists() or destination.is_symlink() or shelf in destination.resolve().parents:
        raise ValueError("Choose a new working directory outside the shelf")
    destination.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=destination.parent) as temp:
        work = Path(temp) / "work"
        copy_project(regular(shelf / key / "source"), work, meta["files"])
        work.rename(destination)
    return destination


def named_parts(parts, pages):
    counts = {p["composition_id"]: p["command_count"] for p in pages}
    result = {}
    for spec in parts:
        name, region = spec.split("=", 1)
        cid, span = region.split(":")
        first, last = map(int, span.split("-"))
        if not name.strip() or name in result or not 1 <= first <= last <= counts.get(cid, 0):
            raise ValueError(f"Invalid or duplicate part: {spec}")
        result[name] = dict(composition_id=cid, command_range=[first, last])
    return result


def capture(shelf, src, title, tags, parent, note, binary, parts=()):
    src = src.resolve()
    if shelf == src or src in shelf.parents or shelf in src.parents:
        raise ValueError("Keep working projects and shelf separate")
    if parent:
        entry(shelf, parent)
    files = inventory(src)
    key = uuid.uuid4().hex[:16]
    shelf.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=shelf) as temp:
        stage = Path(temp) / "snapshot"
        stage.mkdir()
        project = stage / "source"
        copy_project(src, project, files)
        with engine(binary) as call:
            call("open_project", project_root=str(project))
            pages = call("list_compositions")["compositions"]
            if not any(p["command_count"] for p in pages):
                raise ValueError("No saved drawing commands. Call save_project first.")
            for i, page in enumerate(pages):
                png = call("export", composition_id=page["composition_id"],
                           format="png", supersampling=1)
                name = f"page-{i+1}.png"
                (stage / name).write_bytes(png)
                page.update(preview=name, sha256=digest(stage / name))
        if inventory(project) != files:
            raise ValueError("Engine modified the saved source")
        meta = dict(version=1, id=key, parent=parent, title=title, tags=tags, note=note,
                    created=datetime.now(timezone.utc).isoformat(), pages=pages, files=files,
                    parts=named_parts(parts, pages))
        (stage / "record.json").write_text(json.dumps(meta, ensure_ascii=False, indent=2), encoding="utf8")
        stage.rename(shelf / key)
    return key


def records(shelf, query=""):
    rows = [entry(shelf, p.name) for p in shelf.iterdir() if re.fullmatch("[0-9a-f]{16}", p.name)]
    for row in sorted(rows, key=lambda r: r["created"], reverse=True):
        fields = [row["title"], row["note"], row["id"], *row["tags"], *(p["name"] for p in row["pages"])]
        if query.casefold() in " ".join(fields + list(row["parts"])).casefold():
            yield row

def gallery(shelf):
    cards = []
    for r in records(shelf):
        key = r["id"]
        parent = f'<a href="#{r["parent"]}">上一版 {r["parent"]}</a>' if r["parent"] and re.fullmatch("[0-9a-f]{16}", r["parent"]) else "原稿"
        for i, p in enumerate(r["pages"]):
            img = f"{key}/page-{i+1}.png"
            cards.append(f"""<article id="{key if not i else key+'-'+str(i)}">
<a href="{img}"><img loading="lazy" src="{img}" alt="{html.escape(p['name'])}"></a>
<section><small>{html.escape(' · '.join(r['tags']))}</small>
<h2>{html.escape(r['title'])}</h2>{html.escape(p['name'])} · {int(p['width'])} × {int(p['height'])} · {int(p['command_count'])} 条命令
<p>{html.escape(r['note'])}</p>
<p>{' · '.join(html.escape(n) for n,v in r['parts'].items() if v['composition_id']==p['composition_id'])}</p>
<code>{key}</code> · {parent}</section></article>""")
    page = """<!doctype html><html lang="zh"><meta charset=utf-8><meta name=viewport content="width=device-width,initial-scale=1">
<title>StorySeed · 作品库</title><style>
body{margin:5vw auto;width:90%;max-width:1100px;background:#f4f2ec;color:#203c35;font:15px/1.65 system-ui}
header{display:flex;align-items:center;justify-content:space-between;flex-wrap:wrap;margin-bottom:2em}
h1,h2{margin:.15em 0;font-family:Georgia,serif}small,a{color:#876037}
input{padding:1em;border:1px solid #bdb9ad;border-radius:8px;min-width:230px}
main{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(320px,100%),1fr));gap:24px}
article{background:white;border-radius:12px;overflow:hidden}article:target{outline:3px solid #ba8656}
img{width:100%;height:50vh;object-fit:contain}section{padding:22px;border-top:1px solid #eceae2}
code{user-select:all}p{color:#516661}</style>
<header><div>STORYSEED &nbsp; / &nbsp; LOCAL<h1>作品库</h1>点击查看原图，选择版本编号可复制</div>
<input type=search placeholder="搜索作品、标签或版本编号" aria-label="搜索作品"></header><main>"""
    page += "".join(cards) + """</main><script>
document.querySelector('input').oninput=e=>document.querySelectorAll('article').forEach(a=>{
a.hidden=!a.textContent.toLowerCase().includes(e.target.value.trim().toLowerCase())})
</script></html>"""
    with tempfile.NamedTemporaryFile(dir=shelf, delete=False, mode="w", encoding="utf8") as f:
        f.write(page)
    os.replace(f.name, shelf / "index.html")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", type=Path, required=True)
    sub = parser.add_subparsers(dest="action", required=True)
    add = sub.add_parser("add")
    add.add_argument("project", type=Path)
    add.add_argument("--title", required=True)
    add.add_argument("--tag", action="append", default=[])
    add.add_argument("--note", default="")
    add.add_argument("--parent")
    add.add_argument("--part", action="append", default=[], metavar="NAME=cmp_001:1-10")
    add.add_argument("--engine", default="storyseed")
    sub.add_parser("find").add_argument("query", nargs="?", default="")
    get = sub.add_parser("checkout")
    get.add_argument("id")
    get.add_argument("destination", type=Path)
    sub.add_parser("gallery")
    args = parser.parse_args()
    shelf = args.library.resolve()
    if args.action == "add":
        print(capture(shelf, args.project, args.title, args.tag, args.parent, args.note, args.engine, args.part))
        gallery(shelf)
    elif args.action == "checkout":
        print(checkout(shelf, args.id, args.destination))
    elif args.action == "gallery":
        gallery(shelf)
    else:
        for r in records(shelf, args.query):
            print(json.dumps({k:v for k,v in r.items() if k != "files"}, ensure_ascii=False))


if __name__ == "__main__":
    main()
