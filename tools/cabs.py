#!/usr/bin/env python3
"""Draw the cabinets of the page. That of a combo has no panel: with its own
amplifier the page shows the combo, and with another one, this.
   python3 tools/cabs.py     writes assets/cabs/*.webp, or only those named (needs numpy, scipy, Pillow)
Cloth is woven here thread by thread; logos come from the drawings of the amplifiers; sizes are the real ones."""
import io, subprocess
import numpy as np
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter, ImageFont
from scipy.ndimage import gaussian_filter as blur
ROOT = Path(__file__).resolve().parent.parent / "assets"
W = 900

def art(name, box):
    "From the first drawings, as they were at that commit."
    b = subprocess.check_output(["git", "show", f"0a84245:assets/artwork/{name}.webp"], cwd=ROOT.parent)
    return Image.open(io.BytesIO(b)).convert("RGB").crop(box)

def threads(w, h, p, warp, weft, rng, relief=.5):
    "Plain weave, thread by thread: colours of the upright and of the level ones, repeated."
    y, x = np.mgrid[:h * 2, :w * 2] / 2; i, j = (x // p).astype(int), (y // p).astype(int); u, v = x / p % 1 - .5, y / p % 1 - .5
    up = ((i + j) % 2 == 0)[..., None]; bend = lambda across, along: (1 - relief * (2 * across) ** 2) * (1 - .35 * relief * (2 * along) ** 2)
    ti, tj = 1 + .05 * rng.standard_normal(i.max() + 1), 1 + .05 * rng.standard_normal(j.max() + 1)
    c = np.where(up, np.array(warp)[i % len(warp)] * (bend(u, v) * ti[i])[..., None], np.array(weft)[j % len(weft)] * (bend(v, u) * tj[j])[..., None])
    return c.reshape(h, 2, w, 2, 3).mean((1, 3))

def cane(w, h, light, dark, rng, a=9, b=13):
    "Basket cloth: upright strands in staggered rows over a dark ground."
    y, x = np.mgrid[:h * 2, :w * 2] / 2; j = (y // b).astype(int); xs = x + (j % 2) * a / 2; i = (xs // a).astype(int); u, v = xs / a % 1 - .5, y / b % 1 - .5
    m = np.clip(4 * (1 - np.hypot(u / .40, v / .60)), 0, 1); tone = 1 + .05 * rng.standard_normal((j.max() + 1, i.max() + 1))[j, i]
    strand = np.array(light) * (tone * (1.05 - 1.1 * u ** 2 - .9 * v ** 2) * (.94 + .06 * np.cos(u * 6 * np.pi)))[..., None]
    c = np.array(dark) * (.85 + .3 * np.cos(v * 2 * np.pi) ** 2)[..., None] * (1 - m[..., None]) + strand * m[..., None]
    return c.reshape(h, 2, w, 2, 3).mean((1, 3))

def diamonds(w, h, rng, dx=74, dy=118):
    "Vox: gold lines crossing over a red brown weave."
    c = threads(w, h, 3, [(.42, .165, .10), (.33, .12, .075)], [(.38, .145, .09)], rng, .45); y, x = np.mgrid[:h, :w]; n = 1 / np.hypot(1 / dx, 1 / dy)
    for s in (1, -1):
        t = ((x - w / 2) / dx + s * (y - h / 2) / dy) % 1; d = np.minimum(t, 1 - t) * n; m = np.clip(2.6 - d, 0, 1)[..., None]; sh = np.clip(1 - d / 6, 0, 1)[..., None]
        c = c * (1 - .3 * sh); c = c * (1 - m) + np.array([.80, .62, .34]) * (.82 + .18 * np.cos(y * 1.3))[..., None] * m
    return c

def twill(h, w, body, rng):
    "Tweed: fine slanting threads, light and dark."
    y, x = np.mgrid[:h, :w]; t = .5 + .5 * np.sin((x + y) * 2 * np.pi / 6.5); fine = .5 + .5 * np.sin((x - y) * 2 * np.pi / 3.2)
    return np.array(body) * (.74 + .34 * t + .07 * fine + .035 * rng.standard_normal((h, w)))[..., None]

def fendercloth(w, h, rng, light, mid, dark, a=22, b=12):
    "Fender cloth: level threads, one bright and one dark in each band, tied by a light upright one."
    y, x = np.mgrid[:h * 2, :w * 2] / 2; j = (y // b).astype(int); i = (x // a).astype(int); v, u = y % b, x % a
    n = rng.standard_normal; row = 1 + .05 * n(j.max() + 1)[j]; tick = .90 + .10 * np.cos(x * 2 * np.pi / 3 + (v // 2) * np.pi)
    bump = lambda t, c, r: np.clip(1 - ((t - c) / r) ** 2, 0, 1)[..., None]
    c = np.array(mid) * (row * tick * (.86 + .14 * np.cos(v * 2 * np.pi / 2)))[..., None]
    m = bump(v, 8.5, 2.2) ** .6 * (bump(u, a / 2 + 1, a / 2 - 1.2) > .03); c = c * (1 - .92 * m) + np.array(dark) * .92 * m
    m = bump(v, 2.5, 1.7) ** .6; c = c * (1 - m) + np.array(light) * (row * (.92 + .08 * np.cos(x * 2 * np.pi / 5)))[..., None] * m
    m = bump(u, 1.4, 1.5) ** .6 * (.55 + .45 * np.cos(v * 2 * np.pi / b) ** 2)[..., None]; c = c * (1 - m) + np.array(light) * (.96 * (1 + .04 * n(i.max() + 1)[i]))[..., None] * m
    return c.reshape(h, 2, w, 2, 3).mean((1, 3))

silver = lambda w, h, r: fendercloth(w, h, r, (.93, .92, .88), (.70, .69, .655), (.13, .13, .14))
wheat = lambda w, h, r: fendercloth(w, h, r, (.97, .92, .76), (.84, .77, .57), (.47, .39, .24))
def oxblood(w, h, r):
    c = threads(w, h, 4, [(.30, .135, .095), (.24, .10, .07)], [(.27, .115, .08)] * 3 + [(.72, .52, .27)], r); return c

def grain(h, w, rng, deep):
    "Vinyl: small bumps lit from above."
    z = sum(k * (lambda n: n / n.std())(blur(rng.standard_normal((h, w)), s)) for s, k in ((1.3, 1), (3.4, .8)))
    gy, gx = np.gradient(z); return np.clip(-(gy * .8 + gx * .25) * .16 * deep, -.5, .8)

def rounded(h, w, x0, y0, x1, y1, r):
    "Signed distance to a rounded box: below zero is inside."
    y, x = np.mgrid[:h, :w] + .5
    dx, dy = abs(x - (x0 + x1) / 2) - (x1 - x0) / 2 + r, abs(y - (y0 + y1) / 2) - (y1 - y0) / 2 + r
    return np.hypot(np.maximum(dx, 0), np.maximum(dy, 0)) + np.minimum(np.maximum(dx, dy), 0) - r

cover = lambda d: np.clip(.5 - d, 0, 1)[..., None]

def cabinet(name, ratio, body, fabric, piping, corner, logo=None, rim=44, bumps=1.0, slant=False, skids=False, tweed=False):
    rng = np.random.default_rng(8); foot = 12; h = round(W / ratio); H = h + foot
    img, alpha = np.zeros((H, W, 3)), np.zeros((H, W, 1)); yy, xx = np.mgrid[:H, :W]; y = yy / H
    def put(c, colour):
        nonlocal img, alpha; img = img * (1 - c) + np.clip(colour, 0, 1) * c; alpha = np.maximum(alpha, c)
    for x in ((60, W - 220) if skids else (90, W - 142)): put(cover(rounded(H, W, x, h - 14, x + (160 if skids else 52), H - 1, 4)), np.array([.05, .045, .04]))
    box = rounded(H, W, 2, 2, W - 2, h, 17); edge = np.clip(1 + box / 12, 0, 1)
    gy, gx = np.gradient(box); turn = 1 + edge * (-.55 * gy - .3 * abs(gx))
    skin = twill(H, W, body, rng) if tweed else np.array(body) * (1 + grain(H, W, rng, bumps))[..., None]
    put(cover(box), skin * ((1.08 - .26 * y) * turn)[..., None])
    m = rim; inner = rounded(H, W, m, m, W - m, h - m, 8)
    img *= (1 - .55 * np.clip(1 - np.clip(inner, 0, 15) / 15, 0, 1) * (inner > 0))[..., None]; put(cover(inner), np.array([.02] * 3))
    ring = abs(rounded(H, W, m + 6, m + 6, W - m - 6, h - m - 6, 6) + 4); c = np.clip(4.5 - ring, 0, 1)[..., None]
    put(c, np.array(piping) * (np.sqrt(np.clip(1 - (ring / 4.5) ** 2, 0, 1)) * (.8 + .2 * np.sin((xx + yy) * .9)) * (1.05 - .4 * y))[..., None])
    inside = rounded(H, W, m + 14, m + 14, W - m - 14, h - m - 14, 4)
    light = 1.06 - .26 * y
    fall = 1 - .55 * np.exp(np.clip(inside, -200, 0) / 9) - .10 * np.exp(np.clip(inside, -400, 0) / 60)
    if slant:                                                               # the upper half leans back
        k = h * .47; light = light * (1 + .07 * (yy < k) - .22 * np.exp(-((yy - k) / 2.0) ** 2))
    put(cover(inside), fabric(W, H, rng) * (light * fall)[..., None])
    if corner is not None:
        for sx in (0, 1):
            for sy in (0, 1):
                X = xx if not sx else W - 1 - xx; Y = yy if not sy else h - 1 - yy
                q = np.maximum(np.hypot(np.maximum(X - 24, 0), np.maximum(Y - 24, 0)) - 30, np.maximum(X, Y) - 55)
                put(np.clip(.5 - q, 0, 1)[..., None] * cover(box), np.array(corner) * ((.9 + .35 * np.exp(-((X + Y - 36) / 20.0) ** 2) - .3 * sy) * (1 - .35 * np.exp(-(q / 3.0) ** 2)))[..., None])
                s = np.hypot(X - 27, Y - 27); put(np.clip(5 - s, 0, 1)[..., None], np.array(corner) * 1.5 + .10 - s[..., None] * .02)
    out = Image.fromarray((np.concatenate([np.clip(img, 0, 1), alpha], 2) * 255).round().astype("uint8"), "RGBA")
    if logo: logo(out, m, h)
    out.save(ROOT / "cabs" / f"{name}.webp", quality=84, method=6)

def stamp(out, im, x, y):
    "A badge with a little shadow."
    s = Image.new("RGBA", out.size); s.paste((0, 0, 0, 150), (x + 2, y + 4), im.getchannel("A")); out.alpha_composite(s.filter(ImageFilter.GaussianBlur(3))); out.alpha_composite(im, (x, y))

def marshall(out, m, h):
    a = np.asarray(art("marshall-super-bass-1968", (770, 195, 1205, 318)), float) / 255; lum = a.mean(2)
    im = Image.fromarray((np.dstack([a, np.clip((lum - .30) / .22, 0, 1)]) * 255).astype("uint8"), "RGBA"); im = im.resize((300, round(300 * im.height / im.width)), Image.LANCZOS); stamp(out, im, (W - 300) // 2, m + 34)

def fender_logo(width):
    "The badge alone, cut along the edge of its dark plate."
    im = art("fender-super-reverb-1965", (90, 330, 430, 560)); k = 4; mask = Image.new("L", (im.width * k, im.height * k))
    edge = [(30, 118), (33, 104), (42, 90), (58, 70), (78, 54), (94, 49), (106, 48), (116, 54), (119, 64), (119, 82), (127, 83), (132, 92), (142, 94), (152, 88), (160, 82), (172, 76), (184, 68), (194, 61), (196, 44), (200, 28), (206, 19), (216, 18), (221, 26), (219, 42), (222, 48), (236, 46), (240, 32), (248, 25), (258, 25), (266, 30), (274, 36), (275, 46), (284, 49), (300, 39), (311, 41), (314, 50), (308, 62), (290, 73), (250, 97), (200, 127), (150, 157), (110, 180), (100, 186), (98, 197), (90, 208), (78, 209), (62, 212), (52, 213), (50, 206), (54, 194), (55, 184), (62, 180), (78, 170), (82, 158), (84, 140), (72, 137), (62, 132), (50, 132), (38, 131)]
    ImageDraw.Draw(mask).polygon([(x * k, y * k) for x, y in edge], fill=255); im.putalpha(mask.filter(ImageFilter.GaussianBlur(3)).resize(im.size, Image.LANCZOS))
    return im.resize((width, round(width * im.height / im.width)), Image.LANCZOS)

def fender(out, m, h): stamp(out, fender_logo(230), m + 34, m + 30)

def badge(out, m, h):
    im = art("fender-deluxe-tweed-1957", (659, 132, 879, 200)).convert("RGBA"); mask = Image.new("L", im.size); ImageDraw.Draw(mask).rounded_rectangle((0, 0, im.width - 1, im.height + 6), 9, fill=255); im.putalpha(mask)
    im = im.resize((150, round(150 * im.height / im.width)), Image.LANCZOS); stamp(out, im, (W - 150) // 2, 12)

def vox(out, m, h):
    a = np.asarray(art("vox-ac30", (135, 228, 400, 312)), float) / 255; im = Image.fromarray((np.dstack([a, np.clip((a.mean(2) - .24) / .16, 0, 1)]) * 255).astype("uint8"), "RGBA")
    im = im.resize((210, round(210 * im.height / im.width)), Image.LANCZOS); stamp(out, im, (W - 210) // 2, m + 30)

def hiwatt(out, m, h):
    im = Image.new("RGBA", (250, 58)); d = ImageDraw.Draw(im); d.rounded_rectangle((0, 0, 249, 57), 5, fill=(16, 16, 17, 255), outline=(205, 205, 200, 255), width=2)
    f = ImageFont.truetype("/usr/share/fonts/truetype/lato/Lato-Black.ttf", 40); d.text((125, 28), "HIWATT", font=f, fill=(232, 232, 226, 255), anchor="mm"); stamp(out, im, (W - 250) // 2, m + 34)

salt = lambda k: lambda w, h, r: threads(w, h, 4, [(.86 * k,) * 3, (.62 * k,) * 3, (.14 * k,) * 3], [(.80 * k,) * 3, (.14 * k,) * 3, (.60 * k,) * 3], r)
black = lambda w, h, r: threads(w, h, 5, [(.15, .15, .153), (.12, .12, .123)], [(.10, .10, .103)], r, .7)
BLACK, WHITE, GOLD = (.062, .062, .064), (.80, .78, .72), (.78, .62, .34)
cabs = {
    "marshall": (1.0, BLACK, lambda w, h, r: cane(w, h, (.80, .66, .47), (.36, .26, .16), r), WHITE, (.07, .07, .075), marshall, 44, 1.0, True),
    "orange": (1.03, (.86, .33, .04), lambda w, h, r: cane(w, h, (.62, .50, .34), (.20, .135, .085), r, 12, 17), WHITE, (.07, .07, .075), None, 50, .8, False, True),
    "mesa-2": (1.72, BLACK, black, (.17, .17, .17), (.13, .13, .135), None, 42, 1.5),
    "mesa-4": (1.0, BLACK, black, (.17, .17, .17), (.13, .13, .135), None, 42, 1.5),
    "matchless": (1.29, BLACK, salt(.86), WHITE, None, None, 46),
    "bassman": (1.05, (.80, .59, .27), oxblood, (.50, .30, .12), None, badge, 62, .55, False, False, True),
    "deluxe": (1.40, BLACK, silver, (.70, .70, .69), (.45, .45, .45), fender, 40),
    "super": (1.02, BLACK, silver, (.70, .70, .69), (.45, .45, .45), fender, 40),
    "twin": (1.36, BLACK, silver, (.74, .75, .76), (.45, .45, .45), fender, 40),
    "tweed": (1.22, (.80, .59, .27), oxblood, (.50, .30, .12), None, badge, 62, .55, False, False, True),
    "pano": (1.22, BLACK, silver, (.70, .70, .69), (.45, .45, .45), fender, 40),
    "imperial": (1.18, (.085, .072, .066), wheat, (.86, .74, .56), None, None, 48),
    "vox": (1.27, BLACK, diamonds, GOLD, (.07, .07, .075), vox, 44),
    "hiwatt": (1.0, BLACK, salt(.62), WHITE, None, hiwatt, 44),
    "black-4": (1.0, BLACK, salt(.36), GOLD, (.07, .07, .075), None, 44),
    "black-2": (1.42, BLACK, salt(.36), GOLD, (.07, .07, .075), None, 44),
}
def draw(n): cabinet(n, *cabs[n])

if __name__ == "__main__":
    import sys
    from multiprocessing import get_context
    (ROOT / "cabs").mkdir(exist_ok=True)
    with get_context("fork").Pool(3) as pool: pool.map(draw, sys.argv[1:] or cabs, chunksize=1)
