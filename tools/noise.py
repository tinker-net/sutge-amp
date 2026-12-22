#!/usr/bin/env python3
"""Record the Pisound's left input for a few seconds and describe its noise.

Plays nothing. Needs numpy, scipy and arecord. Mute the strings first.
"""
import subprocess
import tempfile

import numpy as np
from scipy.io import wavfile
from scipy.signal import welch

with tempfile.NamedTemporaryFile(suffix=".wav") as f:
    subprocess.run(["arecord", "-q", "-D", "hw:CARD=pisound,DEV=0", "-f", "S32_LE",
                    "-r", "48000", "-c", "2", "-d", "8", f.name], check=True)
    rate, x = wavfile.read(f.name)
x = x[2 * rate:, 0] / 2**31  # the converter settles during the first seconds
freq, power = welch(x, rate, nperseg=rate)
for lo, hi in [(20, 1000), (1000, 5000), (5000, 10000), (10000, 15000), (15000, 24000)]:
    band = power[(freq >= lo) & (freq < hi)].sum()
    print(f"{lo:5}-{hi:5} Hz {10 * np.log10(band + 1e-20):7.1f} dBFS")
db = 10 * np.log10(power * 1.5 + 1e-20)
floor = np.array([np.median(db[max(0, k - 200):k + 200]) for k in range(len(db))])
tones = [k for k in range(1000, 23900)
         if db[k] > floor[k] + 12 and db[k] == db[k - 30:k + 31].max()]
tones.sort(key=lambda k: -db[k])
print("tones:", ", ".join(f"{k} Hz {db[k]:.0f}" for k in tones[:10]) or "none")
