"""Plan a limited set of continuous highlight and shadow shapes for StorySeed.

Digital study only. The reference and first render are used for analysis.
The returned paths have no raster payload or per-point colour changes.
Requires numpy and OpenCV. Run with --help for the standalone interface.
"""

import argparse
import json
from pathlib import Path

import cv2 as cv
import numpy as np


def _ribbon(contour):
    """Round a simplified silhouette with quadratic corners."""
    points = cv.approxPolyDP(contour, 1.35, True).reshape(-1, 2) * 0.5 + 0.25
    if len(points) < 3:
        return []
    edges = points - np.roll(points, 1, axis=0)
    lengths = np.linalg.norm(edges, axis=1)
    tangent = edges * np.minimum(0.45, 3 / np.maximum(0.01, lengths))[:, None]

    def xy(pt):
        return {"x": round(float(pt[0]), 2), "y": round(float(pt[1]), 2)}

    start = xy(points[0] - tangent[0])
    segments = [dict(type="move_to", **start)]
    for j, (x, y) in enumerate(points):
        if j:
            segments.append(dict(type="line_to", **xy(points[j] - tangent[j])))
        end = points[j] + tangent[(j + 1) % len(points)]
        segments.append(dict(type="quad_to", cx=float(x), cy=float(y), **xy(end)))
    segments.append(dict(type="close"))
    return segments


def accents(reference, draft, limit=180):
    """Recover long, high-contrast features missing from a first pass. Inputs are RGB."""
    if reference.shape != draft.shape or reference.ndim != 3 or reference.shape[2] != 3:
        raise ValueError("Expected two equal-size RGB images")
    if reference.dtype != np.uint8 or draft.dtype != np.uint8:
        raise ValueError("Expected 8-bit colour")
    if limit < 0:
        raise ValueError("Negative command budget")
    if limit == 0:
        return []
    light = cv.cvtColor(reference, cv.COLOR_RGB2GRAY).astype(np.float32)
    difference = light - cv.cvtColor(draft, cv.COLOR_RGB2GRAY)
    local = light - cv.GaussianBlur(light, (0, 0), 3.5)
    candidates = []
    for direction in (-1, 1):
        # Follow the entire feature, including well-rendered sections. Reject
        # features already present by testing their average signed residual.
        mask = (local * direction > 11).astype(np.uint8)
        mask = cv.morphologyEx(mask, cv.MORPH_CLOSE, cv.getStructuringElement(cv.MORPH_CROSS, (3, 3)))
        count, ids, stats, _ = cv.connectedComponentsWithStats(mask)
        for i in range(1, count):
            x, y, w, h, area = map(int, stats[i])
            if max(w, h) < 24 or area < 34:
                continue
            region = np.s_[y:y+h, x:x+w]
            selected = ids[region] == i
            need = np.mean(difference[region][selected]) * direction
            if need < 6:
                continue
            # Broad patches belong to the original washes. Keep fine branches.
            if area > 10 * (w + h):
                continue
            outlines, hierarchy = cv.findContours(
                cv.resize(selected.astype(np.uint8), None, fx=2, fy=2, interpolation=cv.INTER_NEAREST),
                cv.RETR_CCOMP, cv.CHAIN_APPROX_SIMPLE, offset=(2*x, 2*y)
            )
            outer = max(range(len(outlines)), key=lambda j: cv.contourArea(outlines[j]))
            # Never flood the interior of a closed eye or jewellery loop.
            if hierarchy[0, outer, 2] >= 0:
                continue
            segments = _ribbon(outlines[outer])
            if not segments:
                continue
            rgb = np.median(reference[region][selected], axis=0).astype(int)
            colour = "#%02X%02X%02X" % tuple(rgb)
            opacity = round(float(np.clip(need / 45, 0.28, 0.87)), 3)
            score = float(need * np.sqrt(area))
            candidates.append((score, dict(type="path_shape", segments=segments,
                                           fill=colour, opacity=opacity)))
    candidates.sort(key=lambda pair: pair[0], reverse=True)
    return [command for _, command in candidates[:limit]]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", type=Path)
    parser.add_argument("draft", type=Path)
    parser.add_argument("output", type=Path, help="New JSON file containing draw commands")
    parser.add_argument("--limit", type=int, default=180)
    args = parser.parse_args()

    def read(path):
        image = cv.imdecode(np.frombuffer(path.read_bytes(), dtype=np.uint8), cv.IMREAD_COLOR)
        if image is None:
            parser.error(f"Cannot decode {path}")
        return cv.cvtColor(image, cv.COLOR_BGR2RGB)

    result = accents(read(args.reference), read(args.draft), args.limit)
    with args.output.open("x", encoding="utf-8") as file:
        json.dump(result, file)


if __name__ == "__main__":
    main()
