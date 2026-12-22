#!/usr/bin/env python3
"""Play the same guitar through SUTGE 0.8 and this engine, preset by preset.

  tools/compare.py [--old ~/SUTGE] [--new target/release/sutge] [filter]

Reports the difference between both as a level relative to the sound. Reads the
captures of the local library; writes only to a temporary folder.
"""
import argparse, json, os, subprocess, sys, tempfile, types
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import numpy as np

sys.dont_write_bytecode = True
a = argparse.ArgumentParser()
a.add_argument("--old", type=Path, default=Path.home() / "SUTGE")
a.add_argument("--new", type=Path, default=Path(__file__).parent.parent / "target/release/sutge")
a.add_argument("--skip", type=float, default=0, help="seconds left out at the start")
a.add_argument("filter", nargs="?", default="")
a = a.parse_args()
LIB = Path.home() / ".local/share/sutge/library"
sys.path.insert(0, str(a.old / "rpi"))
import server

SR, SECONDS = 48000, 5
P1 = "Pedals/Amalgam Pedal Set I/PEDAL IBNZ 808 Drive BAL.nam"
P2 = "Pedals/Amalgam Pedal Set I/PEDAL KLN CENT Boost BAL.nam"
A1 = "Amps/Amalgam Audio/A1/Fender Super Reverb 1965 A1/FNDR BFSR NR Clean BAL DI.nam"
A2 = "Amps/Amalgam Audio/A2/VOX AC30 Top Boost 1964/VX TB30 BR Crunch2 SCP DI.nam"
I1 = "IRs/York Audio/FTWN 212 D120/Mixes/YA FTWN 212 D120 Mix 01.wav"
I2 = "IRs/York Audio/ORNG 412 V30/Mixes/YA ORNG 412 V30 Mix 09.wav"


def guitar():
    rng = np.random.default_rng(1)
    y = np.zeros(SR * SECONDS)
    for k, chord in enumerate([[82.4, 123.5, 164.8, 207.7], [196], [98, 146.8, 246.9, 392]]):
        for j, f in enumerate(chord):
            p, at = int(SR / f), int((k * 1.3 + 0.012 * j) * SR)
            d = np.convolve(np.tile(rng.uniform(-1, 1, p), 3), np.ones(9) / 9, "same")[p:2 * p]
            n = min(int(1.2 * SR), len(y) - at)
            out = np.empty(n)
            for i in range(0, n, p):
                m = min(p, n - i)
                out[i:i + m] = d[:m]
                d = 0.996 * 0.5 * (d + np.roll(d, -1))
            y[at:at + n] += out
    y *= 0.25 / abs(y).max()
    return y[: len(y) // 512 * 512].astype("<f4")


full = dict(model=P1, second=A1, ir=I1, input=.43, output=.12)
amp = dict(second=A2, ir=I1, output=.12)
b = dict(model=A1, enabled=True, slim=1, input_trim_db=-3, output_trim_db=2)
flat = dict(server.PEQ_DEFAULT)
CASES = {
    "amp": amp, "amp a1": dict(amp, second=A1), "lite": dict(amp, slim2=0), "ir only": dict(ir=I1, output=.2),
    "tone": dict(amp, bass=-10, mid=-11, treble=-2), "tone up": dict(amp, bass=6, mid=5, treble=7),
    "peq": dict(amp, peq=dict(flat, enabled=True, low_cut=80, high_cut=7000, bands=[[100, 3, .707], [250, -4, 1], [750, 2, 2], [2200, -3, 1], [6000, 4, .707]])),
    "gate": dict(amp, gate=-45), "comp pre": dict(amp, comp=.6), "comp post": dict(amp, comp=.6, comp_post=1),
    "trims": dict(amp, nam2_in_db=4, nam2_out_db=-5), "two irs": dict(amp, ir2=I2, ir_mix=.3),
    "two irs stereo": dict(amp, ir2=I2, ir_mix=.3, stereo=1, stereo_width=.7),
    "series amps": dict(amp, amp_b=b, output=.02), "reversed amps": dict(amp, amp_b=b, amp_reverse=True, output=.02),
    "parallel": dict(amp, amp_b=b, routing="parallel", amp_balance=.3, ir2=I2),
    "own cabinets": dict(amp, amp_b=b, routing="parallel", cabinet_mode=1, ir2=I2, amp_balance=.6),
    "own cabinets stereo": dict(amp, amp_b=b, routing="parallel", cabinet_mode=1, ir2=I2, stereo=1),
    "pedal": full, "pedal off": dict(full, nam1_enabled=False),
    "two pedals": dict(full, pedals=[dict(id="p1", model=P2, enabled=True, slim=1, input_trim_db=0, output_trim_db=0)], pedal_order=["p1", "nam1"]),
    "your sound": dict(full, input=.426667, bass=-10, mid=-11, treble=-2),
}
for i, n in enumerate(["tremolo", "harmonic", "phaser", "chorus"], 1):
    CASES[n] = dict(amp, chorus=.7, modulation_type=i, chorus_rate=2.3, chorus_depth=.6)
    CASES[n + " post stereo"] = dict(CASES[n], mod_post=1, stereo=1)
for i, n in enumerate(["digital", "analog", "tape"]):
    CASES[n] = dict(amp, delay=.5, delay_type=i, delay_ms=310, delay_feedback=.5)
    CASES[n + " pre"] = dict(CASES[n], delay_post=0)
    CASES[n + " ping"] = dict(CASES[n], stereo=1, pingpong=1)
for i, n in enumerate(["room", "hall", "plate", "spring"], 3):
    CASES[n] = dict(amp, reverb=.4, reverb_type=i, decay=2)
    CASES[n + " stereo"] = dict(CASES[n], stereo=1, ir2=I2)
CASES["spring ir"] = dict(amp, reverb=.4, reverb_type=6, spring_ir=I2)
CASES["hall pre"] = dict(amp, reverb=.4, reverb_post=0)


def run(item):
    name, changes = item
    changes = dict(changes, **{k + "_amount": changes[k] for k in ("comp", "chorus", "delay", "reverb") if k in changes})
    p = server.normalize_layout(dict(server.DEFAULT, **changes))
    c = server.Controller.__new__(server.Controller)
    c.exe, c.args, c.settings, c.library = a.old / "build-stg/stg", types.SimpleNamespace(device="x"), dict(buffer=64, periods=3), LIB
    f = tmp / name.replace(" ", "_")
    f.with_suffix(".json").write_text(json.dumps(p))
    old, new = f.with_suffix(".old"), f.with_suffix(".new")
    r = subprocess.run(c.command(p) + ["--render-in", str(tmp / "in"), "--render-out", str(old)], capture_output=True, text=True)
    s = subprocess.run([a.new, "render", tmp / "in", new, "--preset", f.with_suffix(".json"), "--library", LIB], capture_output=True, text=True)
    if r.returncode or s.returncode:
        return name, None, (r.returncode and r.stderr or s.stderr)[-200:]
    x, y = (np.fromfile(q, "<f4").astype(float) for q in (old, new))
    if len(x) != len(y):
        return name, None, f"lengths {len(x)} {len(y)}"
    skip = int(a.skip * SR) * (2 if p["stereo"] == 1 else 1)
    x, y = x[skip:], y[skip:]
    rms = lambda v: 20 * np.log10(np.sqrt(np.mean(v * v)) + 1e-12)
    old.unlink(), new.unlink()
    return name, rms(x - y) - rms(x), f"level {rms(y) - rms(x):+.2f} dB, {s.stderr.strip()}"


with tempfile.TemporaryDirectory() as t:
    tmp = Path(t)
    guitar().tofile(tmp / "in")
    bad = 0
    with ThreadPoolExecutor(3) as pool:
        for name, db, note in pool.map(run, [(k, v) for k, v in CASES.items() if a.filter in k]):
            bad += db is None
            print(f"{name:22}", "FAILED" if db is None else f"{db:7.1f} dB", " ", note, flush=True)
sys.exit(bool(bad))
