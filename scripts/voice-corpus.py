"""Offline Mandarin pronunciation screening. Requires the Qwen voice environment
plus sherpa-onnx, scipy and a local SenseVoice directory. No automatic downloads.
Reports transcription differences for listening review, not perceptual ratings.
"""
import argparse
from datetime import datetime
import itertools
import json
import os
from pathlib import Path
import random
import runpy
import time
import unicodedata
import wave

CASES = [
    ("敲门", "你听，是谁在敲窗户？", "轻声问身边的朋友，带着好奇，句尾微微上扬。"),
    ("轻声", "是小雨点！听，它在给我们打节拍呢。", "先惊喜地认出小雨点，停一停，再轻快地邀请对方仔细听。"),
    ("兴奋", "那就一起跳吧！", "笑着邀请朋友，简短，兴奋。"),
    ("多音字", "我走到银行门口，又看了一遍行程表。", "像跟同事聊天，语速自然，发音清楚。"),
    ("重复", "请你把这么重的箱子，重新放回架子上。", "耐心地提醒，强调重新两个字。"),
    ("长短", "长长的小路旁，长出了一棵树。", "像在给小朋友讲睡前故事，轻柔而清楚。"),
    ("停顿", "别动。你听……门外是不是有脚步声？", "压低声音，第一句后停一停，有点紧张。"),
    ("急切", "等一等！我的围巾还落在车上呢！", "着急地喊住朋友，轻微喘气，咬字清楚。"),
    ("口语", "嗯，行啊。要不咱们明天再来一趟？", "像随口和熟人商量，亲切放松。"),
    ("低声", "嘘，轻一点儿。小猫刚刚睡着。", "小声提醒朋友，温柔，别把小猫吵醒。"),
    ("儿化", "一会儿到那边儿去，咱俩在门口见。", "随意，像约朋友出门，正常语速。"),
    ("语气", "哦，原来你一直都在这里等我呀。", "先恍然大悟，再流露出一点感动。"),
    ("数字", "现在是晚上八点零五分，离开船还有十五分钟。", "清楚地报时，数字不要连读过快。"),
    ("长句", "我们沿着河边走了很久，天一点一点暗下来，直到最后一盏路灯亮起，才发现小船已经靠岸了。", "娓娓道来，按标点自然停顿，最后略带惊喜。"),
    ("否定", "不，不对。刚才明明是从左边传过来的。", "先迟疑地否定，再肯定地说出判断。"),
    ("尾音", "晚安，明天见。", "温暖而轻柔地道别，收尾干净。"),
]


def normalize(text):
    return "".join(c for c in unicodedata.normalize("NFKC", text) if c.isalnum()).lower()


def distance(a, b):
    row = list(range(len(b)+1))
    for i, left in enumerate(a):
        prev, row = row, [i+1]
        for j, right in enumerate(b):
            row.append(min(row[-1]+1, prev[j+1]+1, prev[j]+(left != right)))
    return row[-1]


def tasks(seeds):
    # Paired comparisons on the same text and speaker. Interleave speakers and
    # sentences; if stopped early, compare only complete groups.
    for seed in seeds:
        pairs = list(itertools.product(range(len(CASES)), ("vivian","serena","uncle_fu")))
        random.Random(seed).shuffle(pairs)
        for i, voice in pairs:
            tag, text, direction = CASES[i]
            for setting, temp, style in [
                ("plain", .9, ""), ("directed", .9, direction), ("cool", .7, direction)
            ]:
                name = f"{seed}-{i:02d}-{voice}-{setting}"
                yield name, tag, setting, dict(text=text, voice=voice, style=style, temperature=temp, seed=seed)


def run(args):
    import numpy as np
    from scipy.signal import resample_poly
    import sherpa_onnx
    args.out.mkdir(parents=True, exist_ok=True)
    report = args.out / "scores.jsonl"
    rows = [json.loads(x) for x in report.read_bytes().splitlines()] if report.exists() else []
    complete = {r["id"] for r in rows}
    end = datetime.fromisoformat(args.until).timestamp()
    if time.time() >= end:
        return
    worker = runpy.run_path(str(Path(__file__).resolve().parents[1]/"crates/storyseed-mcp/src/speech.py"))
    speak = worker["qwen"](args.home/"qwen17", args.threads)
    rec = sherpa_onnx.OfflineRecognizer.from_sense_voice(
        model=str(next(args.asr.glob("*.onnx"))), tokens=str(args.asr/"tokens.txt"),
        num_threads=args.threads, language="zh", use_itn=False)
    with report.open("a", encoding="utf8") as log:
        for name, tag, setting, line in tasks(args.seeds):
            if name in complete:
                continue
            if time.time() + max(75, len(line["text"]) * 3.8) > end or (args.out/"STOP").exists():
                break
            start = time.time()
            raw, rate = speak(line)
            data = np.asarray(raw, dtype=np.float32).reshape(-1)
            if not np.isfinite(data).all() or np.max(np.abs(data)) < .001:
                raise ValueError(f"invalid signal in {name}")
            x = worker["polish"](data,rate)
            with wave.open(str(args.out/(name+".wav")), "wb") as out:
                out.setparams((1,2,rate,0,"NONE",""))
                out.writeframes(np.rint(x*32767).astype("<i2").tobytes())
            stream = rec.create_stream()
            samples = resample_poly(x, 16000, rate)
            stream.accept_waveform(16000,np.pad(samples,(2400,4000)))
            rec.decode_stream(stream)
            text = stream.result.text
            expected = normalize(line["text"])
            result = dict(id=name, tag=tag, setting=setting, **line, recognized=text,
                          differences=distance(expected,normalize(text)), count=len(expected),
                          raw=len(data)/rate, duration=len(x)/rate, cost=round(time.time()-start,2))
            print(json.dumps(result, ensure_ascii=False), file=log, flush=True)
            print(name, text, result["cost"], flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--asr", type=Path, required=True)
    parser.add_argument("--home", type=Path, default=Path(os.environ.get("STORYSEED_VOICE_HOME",Path.home()/".storyseed/voices")))
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--threads", type=int, default=3, choices=range(1,5))
    parser.add_argument("--seeds", type=int, nargs="+", default=[42])
    parser.add_argument("--until", required=True, help="ISO local end time, including date")
    run(parser.parse_args())
