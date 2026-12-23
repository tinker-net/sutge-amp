#!/usr/bin/env python3
"""Correct drawings of equipment after the photographs in the sheets of the captures.
   python3 tools/fix_art.py     takes the originals from commit 0a84245; names after it draw only those"""
import io, subprocess, sys
import numpy as np
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter
from cabs import cloth, ROOT

def load(n):
    b = subprocess.check_output(["git", "show", f"0a84245:assets/artwork/{n}.webp"], cwd=ROOT.parent)
    a = np.asarray(Image.open(io.BytesIO(b)).convert("RGBA"), float) / 255; return a[..., :3].copy(), a[..., 3].copy()
def save(n, rgb, al):
    Image.fromarray((np.dstack([np.clip(rgb, 0, 1), al]) * 255).round().astype("uint8"), "RGBA").save(ROOT / "artwork" / f"{n}.webp", quality=88, method=6)
def soft(mask, r=1.2): return np.asarray(Image.fromarray((mask * 255).astype("uint8")).filter(ImageFilter.GaussianBlur(r)), float)[..., None] / 255
def poly(shape, pts):
    m = Image.new("L", shape[::-1]); ImageDraw.Draw(m).polygon(pts, fill=255); return np.asarray(m) > 0
def grid(a): return np.mgrid[:a.shape[0], :a.shape[1]]

def bassman():
    "1964: blonde vinyl, wheat cloth, light knobs."
    c, al = load("fender-bassman-blonde"); y, x = grid(al); l = c.mean(2); sat = c.max(2) - c.min(2)
    panel = (x > 84) & (x < 1696) & (y > 188) & (y < 328); grille = (x > 66) & (x < 1709) & (y > 376) & (y < 772); handle = (x > 550) & (x < 1228) & (y < 120)
    vinyl = (sat > .16) & ~panel & ~grille & ~(handle & (c[..., 0] < .62) ) & (al > 0); base = np.median(l[vinyl])
    m = soft(vinyl); new = np.array([.92, .865, .715]) * (np.clip(l / base, 0, 1.25) ** .8)[..., None]; c = c * (1 - m) + new * m
    badge = poly(al.shape, [(116, 500), (148, 440), (205, 422), (224, 450), (292, 420), (306, 376), (334, 378), (342, 396), (372, 382), (386, 402), (412, 394), (426, 412), (416, 434), (214, 582), (198, 612), (148, 616), (140, 600), (158, 570), (176, 556), (180, 524), (134, 524)])
    h, w = al.shape; t = cloth("fender-super-reverb-1965", (440, 430, 1230, 1060), w, h, 1.0); t = t.mean(2, keepdims=True) / t.mean() * np.array([.76, .68, .43])
    d = np.minimum.reduce([x - 66, 1709 - x, y - 376, 772 - y]).clip(0); t = t * (1 - .55 * np.exp(-d / 9) - .12 * np.exp(-d / 60))[..., None]
    near = np.asarray(Image.fromarray((badge * 255).astype("uint8")).filter(ImageFilter.GaussianBlur(7)), float)[..., None] / 255; t = t * (1 - .45 * near)
    m = soft(grille & ~badge); c = c * (1 - m) + t * m
    for cx in (399, 545, 904, 1042, 1184):
        r = np.hypot(x - cx, y - 246); m = np.clip(37 - r, 0, 1)[..., None]
        k = np.where(l > .5, .22, .66 + .75 * l + .14 * np.exp(-((x - cx + 11) ** 2 + (y - 234) ** 2) / 300) - .16 * np.clip((r - 27) / 9, 0, 1)); c = c * (1 - m) + np.array([.98, .93, .80]) * k[..., None] * m
    save("fender-bassman-blonde", c, al)

def imperial():
    "The body is almost black; only the front is cream."
    c, al = load("tone-king-imperial-mkii"); l = c.mean(2); m = (c[..., 0] > 1.32 * c[..., 1]) & (c[..., 0] - c[..., 2] > .05) & (l < .5) & (al > 0); base = np.median(l[m]); m = soft(m, 1.5)
    save("tone-king-imperial-mkii", c * (1 - m) + np.array([.115, .098, .09]) * (l / base)[..., None] ** 1.1 * m, al)

def rockerverb():
    "The first version, of 2003: no MKII, and the knobs stand on orange."
    c, al = load("orange-rockerverb-100-mkii"); y, x = grid(al)
    x0, x1, y0, y1 = 1036, 1450, 262, 374; left, right = c[y0:y1, 1012:1034].mean(1), c[y0:y1, 1452:1470].mean(1); t = np.linspace(0, 1, x1 - x0)[None, :, None]
    c[y0:y1, x0:x1] = left[:, None] * (1 - t) + right[:, None] * t + np.random.default_rng(1).normal(0, .006, (y1 - y0, x1 - x0, 1))
    knobs = np.zeros(al.shape, bool)
    for cx, r in ((391, 53), (506, 37), (606, 37), (707, 37), (826, 53), (972, 53), (1082, 37), (1178, 37), (1274, 37), (1388, 53)): knobs |= np.hypot(x - cx, y - 633) < r
    m = soft((x > 314) & (x < 1449) & (y > 556) & (y < 707) & ~knobs, .8); c = c * (1 - m) + c * np.array([1.06, .58, .08]) * m
    save("orange-rockerverb-100-mkii", c, al)

def rat():
    "Whiteface: black letters on a white plate."
    c, al = load("rat"); y, x = grid(al); m = soft((x > 156) & (x < 646) & (y > 410) & (y < 512), .6); save("rat", c * (1 - m) + (1 - c.mean(2, keepdims=True)) * np.array([1.0, .945, .92]) * m, al)

def jtm():
    "Without the strip of floor that came under it."
    c, al = load("marshall-jtm50-1967"); y, x = grid(al)
    feet = (y < 764) & (((x > 170) & (x < 283)) | ((x > 1720) & (x < 1836))); al = np.where((y > 706) & ~feet, 0, al)
    save("marshall-jtm50-1967", c, al)

def run(name): globals()[name]()

if __name__ == "__main__":
    from multiprocessing import Pool
    names = sys.argv[1:] or ["bassman", "imperial", "rockerverb", "rat", "jtm"]
    with Pool(3) as p: p.map(run, names)
