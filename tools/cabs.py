#!/usr/bin/env python3
"""Draw the cabinets of the page. That of a combo has no panel: with its own
amplifier the page shows the combo, and with another one, this.
   python3 tools/cabs.py     writes assets/cabs/*.webp (needs numpy, scipy, Pillow)
Cloth and logos come from the drawings of the amplifiers; sizes are the real ones."""
import numpy as np
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter, ImageFont
from scipy.ndimage import gaussian_filter as blur
ROOT = Path(__file__).resolve().parent.parent / "assets"
W = 900

def art(name, box):
    return Image.open(ROOT / "artwork" / f"{name}.webp").convert("RGB").crop(box)

def cloth(name, box, w, h, scale):
    "A clean piece of cloth of a drawing, mirrored until it covers w x h."
    im = art(name, box); im = im.resize((round(im.width * scale), round(im.height * scale)), Image.LANCZOS)
    a = np.asarray(im, float) / 255
    flat = a / np.maximum(blur(a, (60, 60, 0)), .02) * a.mean((0, 1))      # its own light, out
    row = np.concatenate([flat, flat[:, ::-1]], 1); tile = np.concatenate([row, row[::-1]], 0)
    return np.tile(tile, (h // tile.shape[0] + 1, w // tile.shape[1] + 1, 1))[:h, :w]

def weave(w, h, cell, a, b, rng):
    "Basketweave: squares of threads, one across and the next down."
    y, x = np.mgrid[:h, :w]; odd = ((y // cell + x // cell) % 2)[..., None]
    n = 3; across = .5 + .5 * np.cos((y % cell) / cell * n * 2 * np.pi + np.pi); down = .5 + .5 * np.cos((x % cell) / cell * n * 2 * np.pi + np.pi)
    bow = lambda t: .72 + .28 * np.sin((t % cell + .5) / cell * np.pi)
    c = np.where(odd, np.array(a) * (.62 + .38 * across * bow(x))[..., None], np.array(b) * (.62 + .38 * down * bow(y))[..., None])
    return c * (1 + .05 * rng.standard_normal((h // cell + 1, w // cell + 1)).repeat(cell, 0).repeat(cell, 1)[:h, :w])[..., None]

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

def cabinet(name, ratio, body, fabric, piping, corner, logo=None, cones=(2, 2), rim=44, bumps=1.0, slant=False, skids=False):
    rng = np.random.default_rng(8); foot = 18; h = round(W / ratio); H = h + foot
    img, alpha = np.zeros((H, W, 3)), np.zeros((H, W, 1)); yy, xx = np.mgrid[:H, :W]; y = yy / H
    def put(c, colour):
        nonlocal img, alpha; img = img * (1 - c) + np.clip(colour, 0, 1) * c; alpha = np.maximum(alpha, c)
    for x in ((60, W - 220) if skids else (80, W - 150)): put(cover(rounded(H, W, x, h - 14, x + (160 if skids else 70), H - 2, 5)), np.array([.05, .045, .04]))
    box = rounded(H, W, 2, 2, W - 2, h, 17); edge = np.clip(1 + box / 12, 0, 1)
    turn = 1 + .75 * edge * (yy < 36) - .55 * edge * (yy > h - 36) - .4 * edge * ((xx < 22) | (xx > W - 22))
    put(cover(box), np.array(body) * ((1 + grain(H, W, rng, bumps)) * (1.12 - .34 * y) * turn)[..., None])
    m = rim; inner = rounded(H, W, m, m, W - m, h - m, 8)
    img *= (1 - .55 * np.clip(1 - np.clip(inner, 0, 15) / 15, 0, 1) * (inner > 0))[..., None]; put(cover(inner), np.array([.02] * 3))
    ring = abs(rounded(H, W, m + 6, m + 6, W - m - 6, h - m - 6, 6) + 4); c = np.clip(4.5 - ring, 0, 1)[..., None]
    put(c, np.array(piping) * (np.sqrt(np.clip(1 - (ring / 4.5) ** 2, 0, 1)) * (.8 + .2 * np.sin((xx + yy) * .9)) * (1.05 - .4 * y))[..., None])
    inside = rounded(H, W, m + 14, m + 14, W - m - 14, h - m - 14, 4)
    light = 1.10 - .48 * y + .10 * np.exp(-((xx / W - .42) ** 2 / .09 + (y - .18) ** 2 / .05))
    fall = 1 - .6 * np.exp(np.clip(inside, -200, 0) / 12) - .2 * np.exp(np.clip(inside, -400, 0) / 65)
    cols, rows = cones; r = min((W - 2 * m) / cols, (h - 2 * m) / rows) * .43
    for i in range(rows):
        for j in range(cols):
            d = np.hypot(xx - (m + (W - 2 * m) * (j + .5) / cols), yy - (m + (h - 2 * m) * (i + .5) / rows)); light = light * (1 - .12 / (1 + np.exp((d - r) / 9)))
    if slant:                                                               # the upper half leans back
        k = h * .47; light = light * (1 + .13 * (yy < k) - .30 * np.exp(-((yy - k) / 3.0) ** 2) + .10 * np.exp(-((yy - k + 9) / 5.0) ** 2))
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

def fender(out, m, h):
    im = art("fender-super-reverb-1965", (90, 330, 430, 560)); mask = Image.new("L", im.size)
    ImageDraw.Draw(mask).polygon([(26, 118), (44, 88), (92, 44), (118, 52), (196, 14), (222, 22), (262, 34), (316, 40), (320, 66), (92, 216), (48, 218), (48, 184), (74, 168), (66, 120), (34, 128)], fill=255)
    im.putalpha(mask.filter(ImageFilter.GaussianBlur(1.2))); im = im.resize((230, round(230 * im.height / im.width)), Image.LANCZOS); stamp(out, im, m + 34, m + 30)

def badge(out, m, h):
    im = art("fender-deluxe-tweed-1957", (659, 132, 879, 200)).convert("RGBA"); mask = Image.new("L", im.size); ImageDraw.Draw(mask).rounded_rectangle((0, 0, im.width - 1, im.height + 6), 9, fill=255); im.putalpha(mask)
    im = im.resize((150, round(150 * im.height / im.width)), Image.LANCZOS); stamp(out, im, (W - 150) // 2, 12)

def vox(out, m, h):
    a = np.asarray(art("vox-ac30", (135, 228, 400, 312)), float) / 255; im = Image.fromarray((np.dstack([a, np.clip((a.mean(2) - .24) / .16, 0, 1)]) * 255).astype("uint8"), "RGBA")
    im = im.resize((210, round(210 * im.height / im.width)), Image.LANCZOS); stamp(out, im, (W - 210) // 2, m + 30)

def hiwatt(out, m, h):
    im = Image.new("RGBA", (250, 58)); d = ImageDraw.Draw(im); d.rounded_rectangle((0, 0, 249, 57), 5, fill=(16, 16, 17, 255), outline=(205, 205, 200, 255), width=2)
    f = ImageFont.truetype("/usr/share/fonts/truetype/lato/Lato-Black.ttf", 40); d.text((125, 28), "HIWATT", font=f, fill=(232, 232, 226, 255), anchor="mm"); stamp(out, im, (W - 250) // 2, m + 34)

silver = lambda w, h, rng: cloth("fender-super-reverb-1965", (440, 430, 1230, 1060), w, h, 1.0)
pepper = lambda k: lambda w, h, rng: np.repeat(cloth("fender-twin-reverb-silverface", (640, 420, 1400, 900), w, h, 1.25).mean(2, keepdims=True), 3, 2) * np.array([1, .985, .95]) * k
oxblood = lambda w, h, rng: cloth("fender-deluxe-tweed-1957", (180, 260, 1380, 840), w, h, 1.0) * 1.05
BLACK, WHITE, GOLD = (.062, .062, .064), (.80, .78, .72), (.78, .62, .34)
cabs = {
    "marshall": (1.0, BLACK, lambda w, h, r: weave(w, h, 10, (.80, .665, .49), (.60, .475, .33), r), WHITE, (.07, .07, .075), marshall, (2, 2), 44, 1.0, True),
    "orange": (1.03, (.86, .33, .04), lambda w, h, r: weave(w, h, 14, (.62, .50, .33), (.27, .17, .10), r), WHITE, (.07, .07, .075), None, (2, 2), 50, .8, False, True),
    "mesa-2": (1.72, BLACK, lambda w, h, r: weave(w, h, 6, (.15, .15, .153), (.095, .095, .098), r), (.17, .17, .17), (.13, .13, .135), None, (2, 1), 42, 1.5),
    "mesa-4": (1.0, BLACK, lambda w, h, r: weave(w, h, 6, (.15, .15, .153), (.095, .095, .098), r), (.17, .17, .17), (.13, .13, .135), None, (2, 2), 42, 1.5),
    "matchless": (1.29, BLACK, pepper(.95), WHITE, None, None, (2, 1), 46),
    "bassman": (1.05, (.74, .50, .19), oxblood, (.50, .30, .12), None, badge, (2, 2), 62, .55),
    "deluxe": (1.40, BLACK, silver, (.70, .70, .69), (.45, .45, .45), fender, (1, 1), 40),
    "super": (1.02, BLACK, silver, (.70, .70, .69), (.45, .45, .45), fender, (2, 2), 40),
    "twin": (1.36, BLACK, lambda w, h, r: cloth("fender-twin-reverb-silverface", (640, 420, 1400, 900), w, h, 1.0), (.74, .75, .76), (.45, .45, .45), fender, (2, 1), 40),
    "tweed": (1.22, (.74, .50, .19), oxblood, (.50, .30, .12), None, badge, (1, 1), 62, .55),
    "pano": (1.22, BLACK, lambda w, h, r: cloth("fender-pano-verb", (480, 480, 1160, 1020), w, h, 1.0), (.70, .70, .69), (.45, .45, .45), fender, (1, 1), 40),
    "imperial": (1.18, (.085, .072, .066), lambda w, h, r: cloth("tone-king-imperial-mkii", (180, 420, 1150, 1000), w, h, 1.0), (.86, .74, .56), None, None, (1, 1), 48),
    "vox": (1.27, BLACK, lambda w, h, r: cloth("vox-ac30", (170, 420, 1380, 920), w, h, .9), GOLD, (.07, .07, .075), vox, (2, 1), 44),
    "hiwatt": (1.0, BLACK, pepper(.62), WHITE, None, hiwatt, (2, 2), 44),
    "black-4": (1.0, BLACK, pepper(.42), GOLD, (.07, .07, .075), None, (2, 2), 44),
    "black-2": (1.42, BLACK, pepper(.42), GOLD, (.07, .07, .075), None, (2, 1), 44),
}
def draw(n): cabinet(n, *cabs[n])

if __name__ == "__main__":
    from multiprocessing import get_context
    (ROOT / "cabs").mkdir(exist_ok=True)
    with get_context("fork").Pool(3) as pool: pool.map(draw, cabs, chunksize=1)
