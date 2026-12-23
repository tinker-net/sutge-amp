#!/usr/bin/env python3
"""Correct drawings of equipment after the photographs in the sheets of the captures.
   python3 tools/fix_art.py     takes the originals from commit 0a84245; names after it draw only those"""
import io, subprocess, sys
import numpy as np
from pathlib import Path
from PIL import Image, ImageFilter
from cabs import ROOT

def load(n):
    b = subprocess.check_output(["git", "show", f"0a84245:assets/artwork/{n}.webp"], cwd=ROOT.parent)
    a = np.asarray(Image.open(io.BytesIO(b)).convert("RGBA"), float) / 255; return a[..., :3].copy(), a[..., 3].copy()
def save(n, rgb, al):
    Image.fromarray((np.dstack([np.clip(rgb, 0, 1), al]) * 255).round().astype("uint8"), "RGBA").save(ROOT / "artwork" / f"{n}.webp", quality=88, method=6)
def soft(mask, r=1.2): return np.asarray(Image.fromarray((mask * 255).astype("uint8")).filter(ImageFilter.GaussianBlur(r)), float)[..., None] / 255
def grid(a): return np.mgrid[:a.shape[0], :a.shape[1]]

def rat():
    "Whiteface: black letters on a white plate."
    c, al = load("rat"); y, x = grid(al); m = soft((x > 156) & (x < 646) & (y > 410) & (y < 512), .6); save("rat", c * (1 - m) + (1 - c.mean(2, keepdims=True)) * np.array([1.0, .945, .92]) * m, al)

def run(name): globals()[name]()

if __name__ == "__main__":
    from multiprocessing import Pool
    names = sys.argv[1:] or ["rat"]
    with Pool(3) as p: p.map(run, names)
