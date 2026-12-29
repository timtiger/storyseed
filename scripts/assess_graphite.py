"""Offline, reference-relative graphite diagnostics. Python 3.10+, NumPy, OpenCV."""
import argparse
import base64
from dataclasses import dataclass
import json
from pathlib import Path

import cv2 as cv
import numpy as np


def blur(a, sigma):
    return cv.GaussianBlur(a, (0, 0), sigma)


def rect(box, size):
    if not isinstance(box, (list, tuple)) or len(box) != 4 or any(type(v) is not int for v in box):
        raise ValueError("expected [left, top, width, height] in pixels")
    x, y, w, h = box
    if min(x, y) < 0 or min(w, h) <= 0 or x + w > size[0] or y + h > size[1]:
        raise ValueError(f"rectangle {box} outside {size}")
    return np.s_[y:y+h, x:x+w]


def load_image(root, spec, size):
    """Keep alignment explicit. Never warp a displaced subject back into place."""
    path = root / spec["path"]
    encoded = np.frombuffer(path.read_bytes(), np.uint8)
    raw = cv.imdecode(encoded, cv.IMREAD_UNCHANGED)
    if raw is None or raw.dtype != np.uint8:
        raise ValueError(f"expected an 8-bit image at {path}")
    native = raw.shape[1::-1]
    crop = spec.get("crop", [0, 0, *native])
    region = rect(crop, native)
    w, h = size
    if abs(crop[2] * h / (crop[3] * w) - 1) > .005:
        raise ValueError(f"crop {crop} does not match comparison aspect ratio {w}:{h}")
    # Use the same grayscale conversion for opaque pixels with or without
    # an alpha channel. cvtColor rounds some RGB values differently.
    gray = cv.imdecode(encoded, cv.IMREAD_GRAYSCALE | cv.IMREAD_IGNORE_ORIENTATION)[region]
    if raw.ndim == 3 and raw.shape[2] == 4 and raw[region][:, :, 3].min() < 255:
        alpha = raw[region][:, :, 3].astype(np.float32) / 255
        gray = np.rint(255 - (255 - gray) * alpha).astype(np.uint8)
    gray = cv.resize(gray, (w, h), interpolation=cv.INTER_AREA)
    paper = spec.get("paper", int(np.percentile(gray, 90)))
    if type(paper) is not int or not 1 <= paper <= 255:
        raise ValueError("paper must be an integer between 1 and 255")
    meta = dict(name=spec.get("name", path.stem), file=path.name, original=native,
                crop=crop, paper=paper, estimated="paper" not in spec)
    return np.maximum(0, paper - gray.astype(np.float32)), meta


def direction(a):
    """Axial direction from the structure tensor. Ignore stroke traversal sign."""
    g = blur(a, 1.25)
    x = cv.Sobel(g, cv.CV_32F, 1, 0, scale=.125)
    y = cv.Sobel(g, cv.CV_32F, 0, 1, scale=.125)
    u, v = blur(y*y - x*x, 2.75), blur(-2*x*y, 2.75)
    strength = cv.magnitude(u, v) / (blur(x*x + y*y, 2.75) + 1e-6)
    return np.arctan2(v, u), strength, cv.magnitude(*np.gradient(g))


@dataclass
class Features:
    tone: np.ndarray
    broad: np.ndarray
    detail: np.ndarray
    area: np.ndarray
    edges: np.ndarray
    nearby: np.ndarray
    angle2: np.ndarray
    coherence: np.ndarray
    gradient: np.ndarray


def features(a):
    if a.ndim != 2 or min(a.shape) < 16 or not np.isfinite(a).all():
        raise ValueError("expected a finite 2D darkness map at least 16 × 16")
    a = a.astype(np.float32)
    mid = blur(a, 2)
    edges = cv.Canny(np.rint(blur(a, 1.25)).astype(np.uint8), 16, 40, L2gradient=True)
    nearby = cv.dilate(edges, cv.getStructuringElement(cv.MORPH_ELLIPSE, (5, 5)))
    return Features(mid, blur(a, 8), blur(a, .65) - mid, blur(a, 4) > 8,
                    edges > 0, nearby > 0, *direction(a))


def mean(a, mask):
    return round(float(a[mask].mean(dtype=np.float64)), 4) if mask.any() else None


def percent(count, total):
    return round(100 * int(count) / int(total), 3) if total else None


def evaluate(ref, study, regions):
    """Compare aligned maps. Null denominators stay undefined, including empty paper."""
    if ref.tone.shape != study.tone.shape:
        raise ValueError("unaligned grids")
    delta = study.tone - ref.tone
    obvious = ref.area & (ref.coherence > .55) & (ref.gradient > 3)
    valid = (study.coherence > .25) & (study.gradient > 1.5)
    close = valid & (np.cos(ref.angle2 - study.angle2) >= np.cos(np.pi / 6))
    broad = np.abs(study.broad - ref.broad)
    detail = np.abs(study.detail - ref.detail)

    def measure(region):
        ink = ref.area[region]
        diff = delta[region]
        strong = obvious[region]
        er, es = ref.edges[region], study.edges[region]
        return dict(
            reference_area_px=int(ink.sum()), direction_samples=int(strong.sum()),
            tone_mae=mean(np.abs(diff), ink), broad_mae=mean(broad[region], ink),
            detail_mae=mean(detail[region], ink),
            lighter=mean(np.maximum(-diff, 0), ink), darker=mean(np.maximum(diff, 0), ink),
            extra_on_paper=mean(np.maximum(diff, 0), ~ink),
            direction_15_pct=percent((strong & close[region]).sum(), strong.sum()),
            edge_recall_pct=percent((er & study.nearby[region]).sum(), er.sum()),
            edge_precision_pct=percent((es & ref.nearby[region]).sum(), es.sum()),
        )

    w, h = delta.shape[::-1]
    local = {name: measure(rect(box, (w, h))) for name, box in regions.items()}
    # Rank equal-size patches by absolute error over the entire patch. Include
    # extra marks outside the reference, and suppress overlapping suggestions.
    side = max(16, min(w, h) // 6)
    work = cv.blur(np.abs(delta), (side, side))
    half = side // 2
    work = work[half:half+h-side+1, half:half+w-side+1].copy()
    spots = []
    for _ in range(5):
        _, peak, _, (x, y) = cv.minMaxLoc(work)
        if peak < 1:
            break
        box = [x, y, side, side]
        values = delta[rect(box, (w, h))]
        spots.append(dict(box=box, mae=round(peak, 3),
                          lighter=round(float(np.maximum(-values, 0).mean()), 3),
                          darker=round(float(np.maximum(values, 0).mean()), 3)))
        work[max(0, y-side+1):y+side, max(0, x-side+1):x+side] = 0
    return dict(total=measure(np.s_[:, :]), regions=local, hotspots=spots), delta


def placement_probe(ref, study, regions):
    """Probe the same offsets for every candidate. Never optimize the score."""
    height, width = ref.tone.shape
    scores = {}
    for name, (x, y, w, h) in regions.items():
        if min(x, y, width-x-w, height-y-h) < 2:
            continue
        area = ref.area[y:y+h, x:x+w]
        if not area.any():
            continue
        target = ref.tone[y:y+h, x:x+w]
        scores[name] = np.array([
            np.abs(target - study.tone[y+j:y+h+j, x+i:x+w+i])[area].mean(dtype=np.float64)
            for j in range(-2, 3) for i in range(-2, 3)
        ])
    return scores


def encode(gray):
    ok, buf = cv.imencode(".png", np.rint(gray).clip(0, 255).astype(np.uint8))
    if not ok:
        raise ValueError("could not encode diagnostic map")
    return "data:image/png;base64," + base64.b64encode(buf).decode("ascii")


def analyze(case, root):
    size = case["size"]
    if len(size) != 2 or not all(type(n) is int and 16 <= n <= 4096 for n in size) or np.prod(size) > 5000000:
        raise ValueError("choose a grid of 16–4096 px per side, at most 5 million pixels")
    regions = case.get("regions", {})
    if not case["studies"]:
        raise ValueError("at least one study is required")
    for box in regions.values():
        rect(box, size)
    ref, meta = load_image(root, case["reference"], size)
    report = dict(method="graphite-v1", title=case.get("title", "石墨习作对照"),
                  size=size, reference=meta, regions=regions, studies=[],
                  numpy=np.__version__, opencv=cv.__version__)
    layers = [encode(255 - ref)]
    reference = features(ref)
    for i, spec in enumerate(case["studies"]):
        a, info = load_image(root, spec, size)
        study = features(a)
        result, delta = evaluate(reference, study, regions)
        probe = placement_probe(reference, study, regions)
        if i == 0:
            baseline = probe
        for name, samples in probe.items():
            diff = samples - baseline[name]
            result["regions"][name]["delta_vs_first_25_offsets"] = [
                round(float(diff.min()), 4), round(float(diff.max()), 4)]
        report["studies"].append(dict(image=info, **result))
        # Blue = missing graphite, rust = excess. Neutral gray for agreement.
        weight = np.minimum(np.abs(delta) / 48, 1)[:, :, None]
        colors = np.where((delta > 0)[:, :, None], np.float32([41, 67, 179]), np.float32([166, 103, 18]))
        layers.append([encode(255 - a), encode(247 + weight * (colors - 247))])
    return report, layers


def write_report(case_path, dest):
    case = json.loads(case_path.read_text(encoding="utf-8-sig"))
    report, layers = analyze(case, case_path.parent)
    template = Path(__file__).with_name("assess_graphite.html").read_text(encoding="utf8")
    data = json.dumps([report, layers], allow_nan=False, separators=(",", ":")).replace("<", r"\u003c")
    dest.mkdir(parents=True, exist_ok=False)
    (dest / "index.html").write_text(template.replace("/*DATA*/", data), encoding="utf8")
    (dest / "report.json").write_text(json.dumps(report, ensure_ascii=False, allow_nan=False, indent=2), encoding="utf8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("case", type=Path)
    parser.add_argument("output", type=Path, help="New directory for offline HTML and JSON")
    args = parser.parse_args()
    write_report(args.case, args.output)
