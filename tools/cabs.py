#!/usr/bin/env python3
"""Draw the cabinets of the page from the cloth of the amplifiers.
   python3 tools/cabs.py     writes assets/cabs/*.webp (needs numpy, scipy, Pillow)"""
import numpy as np
from pathlib import Path
from PIL import Image
from scipy.ndimage import gaussian_filter as blur
ROOT = Path(__file__).resolve().parent.parent / "assets"
rng = np.random.default_rng(8)

def cloth(art, box, w, h, scale=1.0):
    "A clean piece of cloth of a drawing, mirrored until it covers w x h."
    im = Image.open(ROOT / "artwork" / f"{art}.webp").convert("RGB").crop(box)
    im = im.resize((round(im.width * scale), round(im.height * scale)), Image.LANCZOS)
    a = np.asarray(im, float) / 255
    flat = a / np.maximum(blur(a, (60, 60, 0)), .02) * a.mean((0, 1))   # its own light, out
    row = np.concatenate([flat, flat[:, ::-1]], 1); tile = np.concatenate([row, row[::-1]], 0)
    reps = (h // tile.shape[0] + 1, w // tile.shape[1] + 1, 1)
    return np.tile(tile, reps)[:h, :w]

def grain(h, w, fine=1.3, deep=1.0):
    "Vinyl: small bumps lit from above."
    n = blur(rng.standard_normal((h, w)), fine); n /= n.std()
    m = blur(rng.standard_normal((h, w)), fine * 2.6); m /= m.std()
    z = n + .8 * m; gy, gx = np.gradient(z)
    return np.clip(-(gy * .8 + gx * .25) * .16 * deep, -.5, .8)

def rounded(h, w, x0, y0, x1, y1, r):
    "Signed distance to a rounded box: below zero is inside."
    y, x = np.mgrid[:h, :w] + .5
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    dx, dy = abs(x - cx) - (x1 - x0) / 2 + r, abs(y - cy) - (y1 - y0) / 2 + r
    return np.hypot(np.maximum(dx, 0), np.maximum(dy, 0)) + np.minimum(np.maximum(dx, dy), 0) - r

def cover(d): return np.clip(.5 - d, 0, 1)[..., None]

def cabinet(name, wide, body, cl, tint, dark, piping, cap, bumps=1.0):
    W, H = 1000, (660 if wide else 1010); foot = 22; h = H - foot
    img = np.zeros((H, W, 3)); alpha = np.zeros((H, W, 1))
    for x in (90, W - 170):                                             # feet
        d = rounded(H, W, x, h - 14, x + 80, H - 2, 6); c = cover(d); img = img * (1 - c) + np.array([.035] * 3) * c; alpha = np.maximum(alpha, c)
    box = rounded(H, W, 2, 2, W - 2, h, 20); c = cover(box)
    y = np.linspace(0, 1, H)[:, None]
    skin = np.array(body) * (1 + grain(H, W, deep=bumps))[..., None]
    edge = np.clip(1 + box / 13, 0, 1)                                    # the edges turn away
    yy, xx = np.mgrid[:H, :W]
    top = edge * (yy < 40); low = edge * (yy > h - 40); side = edge * ((xx < 24) | (xx > W - 24))
    skin = skin * (1.12 - .34 * y)[..., None] * (1 + .75 * top - .55 * low - .4 * side)[..., None]
    img = img * (1 - c) + np.clip(skin, 0, 1) * c; alpha = np.maximum(alpha, c)
    m = 50                                                                # baffle
    inner = rounded(H, W, m, m, W - m, h - m, 9)
    shade = np.clip(1 - np.clip(inner, 0, 16) / 16, 0, 1) * (inner > 0); img *= (1 - .55 * shade)[..., None]
    c = cover(inner); img = img * (1 - c) + .02 * c
    p = rounded(H, W, m + 7, m + 7, W - m - 7, h - m - 7, 7)              # piping: a twisted cord
    ring = abs(p + 4.5); c = np.clip(5 - ring, 0, 1)[..., None]
    cord = np.sqrt(np.clip(1 - (ring / 5) ** 2, 0, 1)) * (.80 + .20 * np.sin((xx + yy) * .85)) * (1.05 - .4 * y)
    img = img * (1 - c) + np.array(piping) * cord[..., None] * c
    inside = rounded(H, W, m + 16, m + 16, W - m - 16, h - m - 16, 4); c = cover(inside)
    g = cl(W, H) * np.array(tint) * dark
    light = 1.10 - .50 * y + .10 * np.exp(-((xx / W - .42) ** 2 / .09 + (yy / H - .18) ** 2 / .05))
    fall = 1 - .62 * np.exp(np.clip(inside, -200, 0) / 13) - .22 * np.exp(np.clip(inside, -400, 0) / 70)   # it sits behind the frame
    speakers = np.zeros((H, W)); n = 1 if wide else 2; r = (h - 2 * m) / n * .42
    for i in range(n):
        for j in range(2):
            cx, cy = W / 2 + (j - .5) * (W - 2 * m) * .49, m + (h - 2 * m) * (i + .5) / n
            speakers += 1 / (1 + np.exp((np.hypot(xx - cx, yy - cy) - r) / 9))
    g = g * (light * fall * (1 - .13 * speakers))[..., None]
    img = img * (1 - c) + np.clip(g, 0, 1) * c
    if cap is not None:                                                   # corners
        for sx in (0, 1):
            for sy in (0, 1):
                X = xx if not sx else W - 1 - xx; Y = yy if not sy else h - 1 - yy
                q = np.maximum(np.hypot(np.maximum(X - 26, 0), np.maximum(Y - 26, 0)) - 34, np.maximum(X, Y) - 62)
                c = np.clip(.5 - q, 0, 1)[..., None] * cover(box); edge2 = np.exp(-(q / 3.0) ** 2) * (q < 1)
                metal = np.array(cap) * (.9 + .35 * np.exp(-((X + Y - 40) / 22.0) ** 2) - .3 * sy)[..., None]
                img = img * (1 - c) + np.clip(metal * (1 - .35 * edge2)[..., None], 0, 1) * c
                s = np.hypot(X - 30, Y - 30); c = np.clip(6 - s, 0, 1)[..., None]
                img = img * (1 - c) + np.clip(np.array(cap) * 1.5 + .10 - s[..., None] * .02, 0, 1) * c
    out = np.concatenate([np.clip(img, 0, 1), alpha], 2)
    Image.fromarray((out * 255).round().astype("uint8"), "RGBA").save(ROOT / "cabs" / f"{name}-{'2' if wide else '4'}.webp", quality=82, method=6)

silver = lambda w, h: cloth("fender-twin-reverb-silverface", (640, 420, 1400, 900), w, h, .9)
grey = lambda w, h: np.repeat(silver(w, h).mean(2, keepdims=True), 3, 2)
brown = lambda w, h: cloth("fender-deluxe-tweed-1957", (180, 260, 1380, 840), w, h, .9)
diamond = lambda w, h: cloth("vox-ac30", (170, 420, 1380, 920), w, h, .9)
BLACK, CREAM, GOLD = (.062, .062, .064), (.80, .77, .68), (.78, .62, .34)
looks = {
    "black": (BLACK, grey, (1, 1, 1), .36, GOLD, (.07, .07, .075), 1.0),
    "silver": (BLACK, silver, (1, 1, 1), .92, (.74, .75, .76), (.42, .42, .42), 1.0),
    "tweed": ((.74, .50, .19), brown, (1, 1, 1), 1.05, (.50, .30, .12), None, .55),
    "vox": (BLACK, diamond, (1, 1, 1), 1.0, GOLD, (.07, .07, .075), 1.0),
    "orange": ((.86, .33, .04), brown, (1.18, 1.22, 1.3), 1.15, CREAM, (.07, .07, .075), .8),
    "grey": ((.12, .12, .125), grey, (1, .98, .95), .66, CREAM, None, 1.0),
}
def draw(n, wide): cabinet(n, wide, *looks[n])

if __name__ == "__main__":
    (ROOT / "cabs").mkdir(exist_ok=True)
    from multiprocessing import get_context
    with get_context("fork").Pool(3) as pool:
        pool.starmap(draw, [(n, w) for n in looks for w in (False, True)])
