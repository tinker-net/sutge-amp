#!/usr/bin/env python3
"""Measure every reverb the same way, from its response to one click.

  tools/effects.py [--bin target/release/sutge] [--decay 1.5]

T60: seconds to fall 60 dB, for low, middle and high notes.
dense: ms until the echoes are as thick as noise. Late means grainy.
peaks: how much the tail stands out at single notes, in dB. 5.6 is perfect
  noise; more is metallic. top: the highest peak over its surroundings.
width: likeness of both sides, 0 is wide. level: of the reverb on a guitar.
"""
import argparse, json, subprocess, tempfile
from pathlib import Path
import numpy as np

SR = 48000
a = argparse.ArgumentParser()
a.add_argument("--bin", default=str(Path(__file__).parent.parent / "target/release/sutge"))
a.add_argument("--decay", type=float, default=1.5)
a = a.parse_args()
KINDS = {3: "Room", 4: "Hall", 5: "Plate", 6: "Spring"}


def render(d, x, **preset):
    x.astype("<f4").tofile(d / "in")
    (d / "p").write_text(json.dumps(dict(output=1, **preset)))
    r = subprocess.run([a.bin, "render", d / "in", d / "out", "--preset", d / "p", "--library", d], capture_output=True, text=True, check=True)
    y = np.fromfile(d / "out", "<f4").astype(float)
    return (y.reshape(-1, 2).T if preset.get("stereo") else y[None]), float(r.stderr.split()[1])


def band(y, f):
    """A smooth band of about an octave, without wrapping round."""
    n = 2 * len(y)
    w = np.fft.rfftfreq(n, 1 / SR)
    g = np.exp(-0.5 * (np.log2(np.maximum(w, 1) / f) / 0.35) ** 2)
    return np.fft.irfft(np.fft.rfft(y, n) * g, n)[: len(y)]


def t60(y):
    e = np.cumsum(y[::-1] ** 2)[::-1]
    db = 10 * np.log10(e / e[0] + 1e-30)
    i, j = np.argmax(db < -5), np.argmax(db < -35)
    return 2 * (j - i) / SR


def dense(y):
    """Normalised echo density: the share of samples beyond one deviation."""
    n = 960
    for i in range(0, SR, 96):
        w = y[i : i + n]
        s = w.std()
        if s > 0 and np.mean(np.abs(w) > s) / 0.3173 > 0.9:
            return 1000 * i / SR
    return float("nan")


def peaks(y):
    n = 1 << 15
    s = y[int(0.12 * SR) :][:n]
    # Undo the decay, or it would widen every peak.
    e = np.sqrt(np.convolve(s**2, np.ones(2400) / 2400, "same")) + 1e-12
    m = 20 * np.log10(np.abs(np.fft.rfft(s / e * np.hanning(len(s)), n)) + 1e-9)
    w = np.fft.rfftfreq(n, 1 / SR)
    m = m[(w > 150) & (w < 3000)]
    m = m - np.convolve(np.pad(m, 100, "edge"), np.ones(201) / 201, "valid")
    return m.std(), m.max()


with tempfile.TemporaryDirectory() as t:
    d = Path(t)
    hit = np.zeros(SR * 5 // 64 * 64)
    hit[64 * 750] = 1  # Once the mix has settled.
    rng = np.random.default_rng(1)
    pluck = np.zeros(SR * 3)
    for k, f in enumerate([110, 165, 220, 277]):
        p = int(SR / f)
        b = rng.uniform(-1, 1, p)
        for i in range(k * 24000 + 24000, len(pluck) - p, p):
            pluck[i : i + p] += 0.1 * b
            b = 0.498 * (b + np.roll(b, 1))
    print(f"{'':11} T60: 200Hz  1kHz  4kHz | dense  peaks  top  width  level   cost")
    for k, name in KINDS.items():
        s = dict(reverb=1, reverb_type=k, decay=a.decay)
        none = render(d, hit, stereo=1)[1]
        y, load = render(d, hit, stereo=1, **s)
        y = y[:, 64 * 750 + 1 :]
        T = [t60(band(y[0], f)) for f in (200, 1000, 4000)]
        w = np.corrcoef(y[0], y[1])[0, 1]
        g = render(d, pluck, stereo=1, **s)[0][0][SR // 2 :]
        level = 10 * np.log10(np.mean(g**2) / np.mean(pluck[SR // 2 :] ** 2))
        p, top = peaks(y[0])
        print(f"{name:11}      {T[0]:5.2f} {T[1]:5.2f} {T[2]:5.2f} | {dense(y[0]):5.0f} {p:6.1f} {top:4.0f}  {w:5.2f} {level:6.1f} {load - none:5.1f} %")
