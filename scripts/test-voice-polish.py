"""Signal checks for speech.py. Requires only NumPy, no models or downloads."""
from pathlib import Path
import runpy

import numpy as np

polish = runpy.run_path(str(Path(__file__).resolve().parents[1] / "crates/storyseed-mcp/src/speech.py"))["polish"]


def test(rate):
    silence = np.zeros(rate//2, dtype=np.float32)
    tone = np.sin(2*np.pi*220*np.arange(rate//2)/rate).astype(np.float32)
    line = np.concatenate([silence, tone, silence, tone, silence])
    raw = line.copy()
    for level in (0.08, 0.2, 1.0):
        out = polish(line * level, rate)
        assert abs(len(out)/rate - 1.73) < 0.012
        assert np.abs(out).max() <= 0.791
        assert out[0] == out[-1] == 0
        start = round(.09*rate)
        assert np.all(out[start+len(tone):start+rate] == 0)
        assert np.corrcoef(out[start:start+len(tone)], tone)[0, 1] > .9999
        assert np.array_equal(out[start:start+len(tone)], out[start+rate:start+rate+len(tone)])
        if level != 1:
            assert abs(np.sqrt(np.mean(out[start:start+len(tone)]**2)) - .1) < .002
    assert np.array_equal(raw, line)
    assert np.array_equal(polish(silence, rate), silence)
    # The final short frame contains a quiet consonant. Never drop the whole tail.
    tail = np.concatenate([line, tone[:rate//200] * .04])
    assert len(polish(tail, rate)) == len(tail) - round(rate*.41)
    assert np.max(np.abs(polish(tone, rate))) < 0.8


if __name__ == "__main__":
    for sample_rate in (8000, 16000, 24000, 44100, 48000):
        test(sample_rate)
    print("PASS: speech edge silence, interior pauses, level, fades, partial windows and headroom")
