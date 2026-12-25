"""Measure fixed interior regions of the graphite study and an optional local PDF.

Python 3.10+ and Pillow 9.1+. --paper additionally requires PyMuPDF. This script
never downloads or redistributes the source images. See docs/graphite-plan.md.
"""
import argparse
import hashlib
import json
from math import floor, hypot
from pathlib import Path
from statistics import mean, median, pstdev

from PIL import Image

EXAMPLES = Path(__file__).resolve().parents[1] / "docs" / "examples"
PAPER_SHA256 = "dce7dab190b12c7f71177bfc9aaad5c86284fcc845d0b561776948ac471511ed"
# Coordinates in the real, upper-left panel of Figure 21(a) (241 x 247).
# Stay away from the irregular edges and both transition zones.
CENTERS = {"4B": (126, 45), "4H": (46, 94), "overlap": (120, 124)}
SMOOTH = {"8H": (90, 37), "3B": (30, 57), "overlap": (74, 77)}
# Additional windows chosen after freezing the transfer model. Same sheets,
# so these reveal spatial variation, not independent population estimates.
SECONDARY = [(104, 199), (202, 152), (143, 117)]
SECONDARY_SMOOTH = [(61, 111), (121, 102), (60, 72)]

# Centre, direction, half-length in 10-pixel steps and half-width in
# scan pixels. Fix the strips before comparing, including the crossings.
STRIPS = {
    "4B": ((120, 125), (-0.31, 0.95), 8, 16),
    "4H": ((120, 125), (0.92, 0.39), 8, 14),
    "8H": ((74, 77), (-0.43, 0.90), 4, 9),
    "3B": ((74, 77), (0.90, 0.43), 5, 10),
}


def profile(image, grade):
    """Bin pixel centres once per pencil, even for a diagonal stroke."""
    (cx, cy), (dx, dy), count, radius = STRIPS[grade]
    length = hypot(dx, dy)
    bins = [[] for _ in range(2 * count + 1)]
    for y in range(image.height):
        v = y + 0.5 - cy
        for x in range(image.width):
            u = x + 0.5 - cx
            if abs(v*dx - u*dy) >= radius*length:
                continue
            i = count + floor((u*dx + v*dy)/(10*length) + 0.5)
            if 0 <= i < len(bins):
                bins[i].append(image.getpixel((x, y)))
    return [(median(b), pstdev(b)) for b in bins]


def check_profiles(path):
    for name, grades, size in [("medium", ("4B", "4H"), (241, 247)),
                               ("smooth-return", ("8H", "3B"), (150, 156))]:
        recipe, side = study(name)
        candidate, flat = study(name + "-flat")
        if candidate != [dict(stroke, tip="flat") for stroke in recipe]:
            raise ValueError(f"Changed more than the tip for {name}")
        scan = reference(path, name == "smooth-return") if path else None
        side, flat = [im.resize(size, Image.Resampling.BOX) for im in (side, flat)]
        for grade in grades:
            ref = profile(scan, grade) if scan else None
            if ref:
                print(f"{grade} scan, {len(ref)} strips: medians {[x for x, _ in ref]}")
            for tip, image in [("side", side), ("flat", flat)]:
                data = profile(image, grade)
                print(f"{grade} {tip}, {len(data)} strips: medians {[x for x, _ in data]}")
                if ref:
                    errors = [mean(abs(a[k] - b[k]) for a, b in zip(ref, data)) for k in (0, 1)]
                    print(f"  mean absolute difference: median {errors[0]:.2f}, stdev {errors[1]:.2f}")
        compare(name + "-flat", flat, name == "smooth-return")


def reference(path, smooth=False):
    import pymupdf

    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != PAPER_SHA256:
        raise ValueError("Unverified PDF edition. Check the figure and source before measuring.")
    with pymupdf.open(stream=data, filetype="pdf") as doc:
        # Only the scans in the upper row. Adjacent images are contour maps.
        xref, left, top, size = ((150, 285, 59, (150, 156)) if smooth
                                 else (147, 65, 60, (241, 247)))
        hits = [info["bbox"] for info in doc[15].get_image_info(xrefs=True)
                if info["xref"] == xref]
        if len(hits) != 1 or abs(hits[0][0]-left) > 1 or abs(hits[0][1]-top) > 1:
            raise ValueError("Unexpected position for physical sample on printed page 42")
        pix = pymupdf.Pixmap(doc, xref)
        if (pix.width, pix.height) != size or pix.n != 1:
            raise ValueError("Unexpected scan dimensions or channels")
        return Image.frombytes("L", size, pix.samples)


def sample(image, center, half, scale):
    x, y = center
    return [image.getpixel((u, v))
            for v in range((y-half)*scale, (y+half)*scale)
            for u in range((x-half)*scale, (x+half)*scale)]


def compare(name, image, smooth=False):
    size = (150, 156) if smooth else (241, 247)
    if image.size == (size[0]*3, size[1]*3):
        image = image.resize(size, Image.Resampling.BOX)
    if image.size != size:
        raise ValueError(f"Wrong study size for {name}")
    values = {}
    for area, center in (SMOOTH if smooth else CENTERS).items():
        pixels = sample(image, center, 8 if smooth else 12, 1)
        values[area] = median(pixels)
        print(f"{name} {area}: median {values[area]:g}, standard deviation {pstdev(pixels):.1f}")
    centers = SECONDARY_SMOOTH if smooth else SECONDARY
    check = [median(sample(image, c, 6 if smooth else 10, 1)) for c in centers]
    print(f"{name} secondary medians: {dict(zip(values, check))}")
    return values


def study(name):
    recipe = EXAMPLES / f"graphite-{name}.json"
    strokes = json.loads(recipe.read_text(encoding="utf8"))["strokes"]
    with Image.open(recipe.with_suffix(".png")) as im:
        expected = (450, 468) if name.startswith("smooth") else (723, 741)
        if im.size != expected:
            raise ValueError(f"Wrong canvas size for {name}")
        return strokes, im.convert("L")


def check_medium():
    original, previous = study("layers")
    strokes, medium = study("medium")
    reversed_strokes, reverse = study("reverse")
    dark_strokes, deep = study("deep")
    if (strokes != [dict(s, paper="medium") for s in original]
            or reversed_strokes != strokes[::-1]
            or dark_strokes != [dict(s, color="#08080A") for s in strokes]):
        raise ValueError("The controls must differ only by paper, order or color")
    for area in ("4B", "4H"):
        if sample(medium, CENTERS[area], 12, 3) != sample(reverse, CENTERS[area], 12, 3):
            raise ValueError(f"Order changed the isolated {area} mark")
    forward = compare("medium", medium)
    for values in [compare("previous", previous), compare("deep", deep), forward]:
        if not values["overlap"] < values["4B"] < values["4H"]:
            raise ValueError("Expected the hard pencil to darken the soft layer")
    control = compare("reverse (internal only)", reverse)
    if control["overlap"] <= forward["overlap"]:
        raise ValueError("Reversal should leave a lighter crossing")


def check_smooth():
    initial, smooth = study("smooth")
    extra, rubbed = study("smooth-return")
    second = initial[1]
    pts = second["points"] + second["points"][-2::-1]
    expected = dict(second, points=pts, pressure=[0.28]*len(pts), corners=list(range(2, len(pts))))
    if extra != [initial[0], expected] or second["pressure"] != [0.28]*len(second["points"]):
        raise ValueError("Expected a single return along the 3B path")
    a = compare("smooth", smooth, True)
    b = compare("smooth-return", rubbed, True)
    for values in (a, b):
        if not values["3B"] < values["overlap"] < values["8H"]:
            raise ValueError("Expected less pickup on the hard underdrawing")
    if a["8H"] != b["8H"] or a["3B"] <= b["3B"] or a["overlap"] <= b["overlap"]:
        raise ValueError("Returning should darken only the 3B path")


def neighbor_difference(gray, center):
    # Equal weight for all horizontal and vertical neighbours in a 12x12
    # window. Skip row wraps. This distinguishes flecks from broad mottling.
    pixels = sample(gray, center, 6, 1)
    return mean(abs(pixels[i] - pixels[i + shift]) for shift in (1, 12)
                for i in range(144 - shift) if shift == 12 or i % 12 != 11)


def check_imprint(path):
    original, flat = study("smooth-return-flat")
    revised, imprint = study("smooth-imprint")
    if revised != [dict(original[0], imprint=True), original[1]]:
        raise ValueError("Only the hard stroke should enable imprint")
    if sample(flat, SMOOTH["3B"], 8, 3) != sample(imprint, SMOOTH["3B"], 8, 3):
        raise ValueError("Imprint affected the untouched 3B sample")
    flat, imprint = [im.resize((150, 156), Image.Resampling.BOX) for im in (flat, imprint)]
    compare("imprint", imprint, True)
    scan = reference(path, True) if path else None
    for name, gray in [("scan", scan), ("flat", flat), ("imprint", imprint)]:
        if gray is not None:
            for center in [SMOOTH["overlap"], SECONDARY_SMOOTH[2], SMOOTH["8H"]]:
                print(f"{name} {center} mean neighbor difference {neighbor_difference(gray,center):.2f}")
    if scan:
        for grade in ("8H", "3B"):
            ref = profile(scan, grade)
            test = profile(imprint, grade)
            errors = [mean(abs(a[k]-b[k]) for a,b in zip(ref,test)) for k in (0,1)]
            print(f"{grade} imprint mean absolute difference: median {errors[0]:.2f}, stdev {errors[1]:.2f}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--paper", type=Path)
    args = parser.parse_args()
    print("Gray values at scan dimensions (3x3 box averages for rendered swatches)")
    if args.paper:
        compare("Figure 21(a)", reference(args.paper))
        compare("Figure 21(b)", reference(args.paper, True), True)
    check_medium()
    check_smooth()
    check_profiles(args.paper)
    check_imprint(args.paper)
    with Image.open(EXAMPLES / "graphite-passes.png") as im:
        gray = im.convert("L")
        for y in [96, 244]:
            row = [median(sample(gray, (124 + 216*i, y), 12, 1)) for i in range(4)]
            print(f"1/2/4/8 traversals, y={y}: {row}")
            if y == 244 and not all(a > b for a, b in zip(row, row[1:])):
                raise ValueError("Expected progressively darker repeated strokes")


if __name__ == "__main__":
    main()
