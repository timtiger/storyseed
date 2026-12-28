"""Local TTS worker. StorySeed embeds this file and supplies a batch via stdin."""
import json
import os
import sys
import time
import wave
from pathlib import Path


def kokoro(folder, threads):
    import sherpa_onnx as onnx
    # sherpa takes a comma-separated lexicon. Resolve the fixed model files
    # from its directory so even a parent path containing commas works.
    os.chdir(folder)
    model = onnx.OfflineTtsKokoroModelConfig(
        model="model.int8.onnx", voices="voices.bin", tokens="tokens.txt",
        lexicon="lexicon-zh.txt,lexicon-us-en.txt",
    )
    config = onnx.OfflineTtsConfig(
        model=onnx.OfflineTtsModelConfig(kokoro=model, num_threads=threads, provider="cpu"),
        rule_fsts="phone-zh.fst,date-zh.fst,number-zh.fst",
    )
    if not config.validate():
        raise ValueError("invalid Kokoro model files")
    engine = onnx.OfflineTts(config)

    def speak(line):
        audio = engine.generate(line["text"], sid=int(line["voice"]), speed=line.get("speed", 1.0))
        return audio.samples, audio.sample_rate

    return speak


def qwen(folder, threads):
    os.environ.update(HF_HUB_OFFLINE="1", TRANSFORMERS_OFFLINE="1",
                      HF_HUB_DISABLE_TELEMETRY="1", TOKENIZERS_PARALLELISM="false")
    import torch
    torch.set_num_threads(threads)
    from qwen_tts import Qwen3TTSModel
    model = Qwen3TTSModel.from_pretrained(
        str(folder), device_map="cpu", dtype=torch.float32, attn_implementation="sdpa",
        local_files_only=True,
    )

    def speak(line):
        torch.manual_seed(line.get("seed", 42))
        with torch.inference_mode():
            waves, rate = model.generate_custom_voice(
                text=line["text"], speaker=line["voice"], language="Chinese", max_new_tokens=360,
                instruct=line.get("style", ""), temperature=line.get("temperature", 0.9),
            )
        return waves[0], rate

    return speak


def polish(data, rate):
    """Gate only the edges. Retain quiet consonants, breaths and internal pauses."""
    import numpy as np
    block = round(rate * 0.01)
    padded = np.pad(data, (0, -len(data) % block))
    power = np.mean(padded.reshape(-1, block)**2, axis=1)
    # Keep 90 ms before and 140 ms after the first/last audible window.
    edges = np.flatnonzero(power > power.max() * 0.0001)
    if not len(edges):
        return data
    first = max(0, (edges[0] - 9) * block)
    end = min(len(data), (edges[-1] + 15) * block)
    result = data[first:end].copy()
    fade = np.linspace(0, 1, round(rate * 0.004), dtype=np.float32)
    result[:len(fade)] *= fade
    result[-len(fade):] *= fade[::-1]
    # Match voiced-window RMS near -20 dBFS, limit gain to ±9 dB and
    # leave 2 dB peak headroom for the final mix. Never compress syllables.
    rms = np.sqrt(power[power > power.max() * 0.01].mean())
    gain = np.clip(0.1 / rms, 0.355, 2.82)
    return result * min(gain, 0.79 / max(1e-6, float(np.abs(result).max())))


def main():
    batch = json.load(sys.stdin)
    folder = Path(os.environ["STORYSEED_VOICE_HOME"]).resolve()
    dest = Path.cwd()
    start = time.perf_counter()
    import numpy as np
    threads = min(4, os.cpu_count() or 1)
    if batch["engine"] == "kokoro":
        speak = kokoro(folder/"kokoro-int8-multi-lang-v1_1", threads)
    elif batch["engine"] in ("qwen", "qwen17"):
        speak = qwen(folder/batch["engine"], threads)
    else:
        raise ValueError("unsupported voice engine")
    report = {"load_seconds": time.perf_counter()-start, "lines": []}
    for i, line in enumerate(batch["lines"]):
        start = time.perf_counter()
        samples, rate = speak(line)
        elapsed = time.perf_counter()-start
        data = np.asarray(samples, dtype=np.float32).reshape(-1)
        if not 8000 <= rate <= 48000 or not 0.1 <= len(data)/rate < 30:
            raise ValueError("invalid voice duration or sample rate")
        peak = float(np.max(np.abs(data)))
        if not np.isfinite(peak) or peak < 0.001:
            raise ValueError("empty or invalid speech")
        raw_seconds = len(data)/rate
        if line.get("polish"):
            data = polish(data, rate)
            peak = float(np.max(np.abs(data)))
            if peak < 0.001 or len(data)/rate < 0.1:
                raise ValueError("speech too short after trimming")
        pcm = np.rint(data * (32767 * min(1, 0.96 / peak))).astype("<i2")
        with wave.open(str(dest/f"{i}.wav"), "wb") as out:
            out.setparams((1, 2, rate, 0, "NONE", ""))
            out.writeframes(pcm.tobytes())
        report["lines"].append({"seconds": len(data)/rate, "raw_seconds": raw_seconds,
                                "synthesis_seconds": elapsed})
    (dest/"report.json").write_text(json.dumps(report), encoding="utf8")


if __name__ == "__main__":
    main()
