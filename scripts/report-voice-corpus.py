"""Summarize matched Qwen recordings. Render a self-contained, offline listening page."""
import argparse
import base64
from collections import Counter, defaultdict
import html
import json
import math
from pathlib import Path
import random
from statistics import median

SETTINGS = dict(plain="无提示 · 0.9", directed="表演提示 · 0.9", cool="表演提示 · 0.7")


def read(folder):
    by_key = defaultdict(dict)
    for entry in (folder/"scores.jsonl").read_bytes().splitlines():
        r = json.loads(entry)
        if r["setting"] not in SETTINGS or not math.isfinite(r["duration"]) or r["duration"] <= 0:
            raise ValueError("invalid voice record")
        key = (r["tag"], r["text"], r["voice"], r["seed"])
        if r["setting"] in by_key[key]:
            raise ValueError(f"duplicate reading of {key}")
        by_key[key][r["setting"]] = r
    pairs = [g for g in by_key.values() if g.keys() == SETTINGS.keys()]
    return pairs, sum(map(len,by_key.values()))


def stats(rows):
    return dict(samples=len(rows), exact=sum(not r["differences"] for r in rows),
                differences=sum(r["differences"] for r in rows), characters=sum(r["count"] for r in rows),
                median_duration=round(median(r["duration"] for r in rows),3),
                median_cost=round(median(r["cost"] for r in rows),2))


def summarize(pairs, total):
    if not pairs:
        raise ValueError("need at least one complete set of plain, directed and cool recordings")
    rows = [r for group in pairs for r in group.values()]
    result = dict(total=total, matched_sets=len(pairs), unmatched=total-len(rows),
                  seconds=round(sum(r["duration"] for r in rows),2),
                  by_setting={k:stats([g[k] for g in pairs]) for k in SETTINGS})
    for field in ("voice","tag","seed"):
        result["by_"+field]={k:stats([r for r in rows if r[field]==k]) for k in sorted({r[field] for r in rows})}
    for a,b in [("plain","directed"),("directed","cool")]:
        def delta(group):
            return group[b]["differences"]-group[a]["differences"]
        result[a+"_to_"+b]=dict(Counter("fewer" if delta(g)<0 else "more" if delta(g)>0 else "tie" for g in pairs))
    return result


HEAD = """<!doctype html><html lang="zh"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>对白试听 · StorySeed</title>
<style>
body{max-width:980px;margin:auto;padding:4vh 5vw 10vh;background:#f8f5ed;color:#173d3c;font:16px/1.6 system-ui,sans-serif}
h1{font-size:clamp(26px,5vw,42px);margin:8px 0}
h2{font:600 20px/1.5 system-ui,sans-serif;margin:10px 0 18px}
section{background:white;border:1px solid #e4dece;border-radius:14px;padding:24px;margin-top:20px}
small,summary{color:#58675e}summary{cursor:pointer;padding-top:12px}
.grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(240px,100%),1fr));gap:14px}
label{display:flex;align-items:center;gap:6px;padding:8px 0;cursor:pointer}
input{accent-color:#186a68;width:18px;height:18px}audio{width:100%}
button{background:#173d3c;border:none;border-radius:6px;padding:8px 16px;color:white;cursor:pointer}
</style><header><small>STORYSEED　 /　 千问 1.7B</small><h1>同一句话，三种读法</h1>
<p>先听，再展开参数。每组都用同一段台词、音色和随机种子，三个版本顺序已打乱。每段音频都经过同样的首尾处理和音量调整。</p>
<p>选出听起来自然的一版，也可以跳过。选择仅在当前页面有效。自动转写只用来找值得复听的地方。</p></header><form>"""
FOOT = """<p><button type="reset">清空选择</button></p></form>
<script>document.addEventListener("play",e=>document.querySelectorAll("audio").forEach(a=>{if(a!==e.target)a.pause()}),true)</script></html>"""


def listening(folder, groups):
    out = [HEAD]
    rng = random.Random(704)
    for index, group in enumerate(groups, 1):
        row = group["directed"]
        text = html.escape(row["text"])
        out.append(f'<section><small>{index:02}　{html.escape(row["tag"])} · {html.escape(row["voice"])}</small><h2>{text}</h2><div class="grid">')
        labels = []
        settings = list(SETTINGS)
        rng.shuffle(settings)
        for letter, key in zip("ABC",settings):
            r = group[key]
            file = folder/(r["id"]+".wav")
            if file.resolve().parent != folder.resolve():
                raise ValueError("invalid file")
            data = base64.b64encode(file.read_bytes()).decode("ascii")
            out.append(f'<div><audio controls preload="none" aria-label="版本 {letter}" src="data:audio/wav;base64,{data}"></audio>'
                       f'<label><input type="radio" name="line-{index}">更喜欢 {letter}</label></div>')
            labels.append(f'<p>{letter}　{SETTINGS[key]}　{r["duration"]:.2f} 秒　转写「{html.escape(r["recognized"])}」</p>')
        out.append('</div><details><summary>查看参数和转写</summary>')
        out.append(f'<p>种子 {int(row["seed"])}　表演提示「{html.escape(row["style"])}」</p>')
        out.extend(labels)
        out.append('</details></section>')
    return "".join(out)+FOOT


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--out", type=Path)
    parser.add_argument("--examples", nargs="*", default=["轻声","急切","停顿","低声","多音字","口语"])
    args = parser.parse_args()
    groups,total = read(args.folder)
    summary = summarize(groups,total)
    print(json.dumps({k:v for k,v in summary.items() if k not in ("by_tag","by_seed")},ensure_ascii=False))
    if not args.out:
        return
    selected = []
    for index,tag in enumerate(args.examples):
        options = [g for g in groups if g["plain"]["tag"]==tag]
        if options:
            preferred = ["serena","vivian","uncle_fu"][index%3]
            selected.append(next((g for g in options if g["plain"]["voice"]==preferred),options[0]))
    if not selected:
        raise ValueError("no matched cases with selected tags")
    summary["examples"]=[g["plain"]["id"].removesuffix("-plain") for g in selected]
    page = listening(args.folder,selected)
    args.out.mkdir(parents=True,exist_ok=True)
    with (args.out/"report.json").open("x",encoding="utf8") as f:
        json.dump(summary,f,ensure_ascii=False,indent=2)
    with (args.out/"listen.html").open("x",encoding="utf8") as f:
        f.write(page)


if __name__=="__main__":
    main()
