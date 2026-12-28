"""Join 2–8 local StorySeed WAV takes for listening at matched loudness.

Development tool only. Requires NumPy and FFmpeg on PATH. Each take gets a
constant gain. No limiting, dynamic compression, resampling or silence removal.
"""
import argparse
import json
from pathlib import Path
import subprocess
import wave

import numpy as np


def measure(path):
    with wave.open(str(path), "rb") as audio:
        if (audio.getnchannels(), audio.getsampwidth(), audio.getframerate()) != (1, 2, 24000):
            raise ValueError(f"{path}: expected mono 24 kHz signed 16-bit PCM")
        if not 0.4 <= audio.getnframes()/24000 <= 30:
            raise ValueError(f"{path}: use takes between 0.4 and 30 seconds")
        pcm = audio.readframes(audio.getnframes())
    run = subprocess.run(
        ["ffmpeg", "-hide_banner", "-f", "s16le", "-ar", "24000", "-ac", "1", "-i", "pipe:0",
         "-af", "loudnorm=print_format=json", "-f", "null", "-"],
        input=pcm, capture_output=True, check=True,
    )
    info = run.stderr.decode("utf-8", errors="replace")
    data = json.loads(info[info.rindex("{"):info.rindex("}")+1])
    level, peak = float(data["input_i"]), float(data["input_tp"])
    if not np.isfinite([level, peak]).all():
        raise ValueError(f"{path}: cannot measure loudness")
    return np.frombuffer(pcm, dtype="<i2").astype(np.float64), level, peak


def compare(paths, output):
    if not 2 <= len(paths) <= 8:
        raise ValueError("supply 2 to 8 WAV files in playback order")
    takes = [measure(p) for p in paths]
    # Use one target for the group. Allow 1.5 dB true-peak headroom.
    target = min(-22, min(level - peak - 1.5 for _, level, peak in takes))
    print(f"Target {target:.2f} LUFS")
    parts = [bytes(2400*2)]
    for i, (pcm, level, _) in enumerate(takes):
        if i:
            parts.append(bytes(16800*2))
        gain = target - level
        print(f"{sum(map(len, parts))/48000:.2f}s {paths[i].name} {gain:+.2f} dB")
        adjusted = np.rint(pcm * 10**(gain/20))
        if np.max(np.abs(adjusted)) > 32767:
            raise ValueError("gain would clip the signal")
        parts.append(adjusted.astype("<i2").tobytes())
    parts.append(bytes(4800*2))
    with output.open("xb") as f, wave.open(f, "wb") as out:
        out.setparams((1, 2, 24000, 0, "NONE", ""))
        out.writeframes(b"".join(parts))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("takes", nargs="+", type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    compare(args.takes, args.out)
