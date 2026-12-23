#!/usr/bin/env python3
"""Turn the capture sheets of Amalgam (PDF) into the data that the page shows.

  tools/sheets.py PDF_FOLDER LIBRARY OUTPUT.json

Needs pdftotext (poppler-utils). The sheets are commercial: neither they nor
what comes out of here goes into the repository. It lives with the library.
"""
import json
import pathlib
import re
import subprocess
import sys

# Sheet -> version of its captures, and folder of its cabinets in the library.
SHEETS = {
    "BASS MRSH SB100 NAMEDI": ("A1", "Marshal Super Bass 1968"),
    "FNDR BFSR NAMCDI": ("A1", "Fender Black Face Super Reverb 1965"),
    "FNDR BFSR V2": ("A2", "Fender Black Face Super Reverb 1965"),
    "FNDR BLBM NAMCDI": ("A1", "Fender Bassman 1964"),
    "FNDR PANO NAMDIa2": ("A2", "Fender Pano-Verb 2025"),
    "FNDR TWDLX NAMEDI": ("A1", "Fender Deluxe 1957"),
    "MRSH JT50 NAMCDI": ("A1", "Marshall JTM-50 1967"),
    "ORNG GR100 NAMEDI": ("A1", "Orange GRO-100 1972"),
    "ORNG RV100 NAMEDI": ("A1", "Orange Rockerverb 100 2003"),
    "PEDAL SET I NAM DI": ("A1", "Pedal SET"),
    "TK IMP DIv2": ("A2", "Tone King Imperial MKII 2022"),
    "TK IMP NAMCDI": ("A1", "Tone King Imperial MKII 2022"),
    "VX TB30 TCNv2": ("A2", "VOX AC30 Top Boost 1964"),
}
# Cabinets of each sheet, as files of that folder. The sheet of the Bassman says
# that there are four and does not name them: they are the four of its folder.
CABS = {
    "BASS MRSH SB100 NAMEDI": ["MRSH 1960A G12M25 75Hz V2", "MRSH 1960A G12M25W 75Hz Pulsonic"],
    "FNDR BFSR NAMCDI": ["FNDR 2x12 1965 EV12L", "FNDR 2x12 1965 EV12L BRI", "FNDR 2x12 1965 C12N", "FNDR 2x12 1965 C12N BRI"],
    "FNDR BFSR V2": ["FNDR BFSR 4X10 CTS", "FNDR BFSR 4X10 CTS LP6K v2", "FNDR BFSR 4X10 + 1X15 JBL HP80 LP6K"],
    "FNDR BLBM NAMCDI": ["FNDR 2x12 1965 EV12L", "FNDR 2x12 1965 EV12L BRI", "FNDR 2x12 1965 C12N", "FNDR 2x12 1965 C12N BRI"],
    "FNDR PANO NAMDIa2": ["FNDR PANO 1X15 JEN V2", "FNDR PANO 1X15 JEN V2 HP80 LP6K", "FNDR PANO 1X10 JEN v1", "FNDR PANO 1X10 JEN v1 LP 6kHz"],
    "FNDR TWDLX NAMEDI": ["FNDR TWDLX 1x12 Jensen P12R", "VOX 2x12 1964 Silver Alnico", "FNDR 2x12 1965 Jensen C12N"],
    "MRSH JT50 NAMCDI": ["MRSH 1960A G12M25 75Hz Pulsonic", "MRSH 1960A 1968 G12H30 55Hz Pulsonic", "MRSH 1960A 1968 G12 65"],
    "ORNG GR100 NAMEDI": ["ORNG 4X12 G12H30 55Hz Pulsonic"],
    "ORNG RV100 NAMEDI": ["ORNG 4X12 V30", "MRSH 1960A G12M25W 75Hz Pulsonic"],
    "TK IMP DIv2": ["MTCH 2X12 G12H75 Cream", "FNDR BFSR 4X10 CTS LP6K v2"],
    "TK IMP NAMCDI": ["TK IMP 1X12 G12M65", "TK IMP 1X12 G12M65 BRI", "MRSH 1960A 1968 G12M25 75Hz Pulsonic", "MRSH 1960A 1968 G12M25 75Hz Pulsonic BRI"],
    "VX TB30 TCNv2": ["VX 2X12 Alnico SIlver V4 LP6K", "VX 2X12 Alnico SIlver V3 LP6K", "VX 2X12 Alnico SIlver V3 LP8K"],
}
# Amplifiers of the pedal set: the sheet gives their cabinet, not their knobs.
PEDAL_AMPS = {
    "MRSH JT50 I Edge PED": "MRSH 1960A G12M25W 75Hz Pulsonic",
    "MTCH PHNX I Edge PED": "MTCH PHNX 2X12 G12M25 G12H30",
    "TRCK CRS NR Edge PED": "TRCK 2x12 WGS 12-65B",
}
# Files named unlike the sheet. "nth" when the sheet repeats a name; "sure" when
# only the spelling changes, so that the page need not mention it.
NAMED = {
    ("FNDR BLBM NAMCDI", "FNDR BLBM NR LEAD BAL KLN"): ("FNDR BLBM NR LEAD BRI KLN", 0, False),
    ("FNDR TWDLX NAMEDI", "FNDR TWDLX IN CLEAN WRM"): ("FNDR TWDLX IN CLEAN BAL", 1, False),
    ("FNDR TWDLX NAMEDI", "FNDR TWDLX IN CLEAN FAT"): ("FNDR TWDLX MC CLEAN FAT", 0, False),
    ("FNDR TWDLX NAMEDI", "FNDR TWDLX IN DIMED2 BAL"): ("FNDR TWDLX JU DIMED2 BAL", 0, False),
    ("ORNG RV100 NAMEDI", "ORNG RV100 OD CRUNCH THM"): ("ORNG RV100 OD CRUNCH THN", 0, True),
    ("ORNG RV100 NAMEDI", "ORNG RV100 CL DRIVE BAL BSB"): ("ORNG RV100 OD DRIVE BAL BSB", 0, False),
    ("ORNG RV100 NAMEDI", "ORNG RV100 CL DRIVE WRM 808"): ("ORNG RV100 OD DRIVE WRM 808", 0, False),
    ("ORNG RV100 NAMEDI", "ORNG RV100 OD DIMED BAL2"): ("ORNG RV100 OD DIMED BAL", 1, False),
    ("ORNG RV100 NAMEDI", "ORNG RV100 OD GAIN BRI2"): ("ORNG RV100 OD GAIN BRI", 1, False),
    ("VX TB30 TCNv2", "VX TB30 BR LEAD BAL TMY"): ("VX TB30 BR DRIVE BAL TMY", 1, False),
}
AMP = {"V": "Volume", "T": "Treble", "M": "Middle", "B": "Bass", "D": "Drive", "C": "Cut"}
# The lead channel of the Imperial has other knobs behind the same letters.
TK_LEAD = {**AMP, "T": "Tone", "M": "Mid-bite"}
FLAGS = {"LO": "Low input", "BRI": "Bright switch on", "-10DB": "-10 dB", "6V6": "6V6 tubes"}
WORDS = {"VOL": "Volume", "TREBLE": "Treble", "MIDDLE": "Middle", "MIDS": "Middle", "BASS": "Bass",
         "PRES": "Presence", "HIGH": "High volume", "NORM": "Normal volume", "TONE": "Tone",
         "BITE": "Mid-bite", "FAC": "FAC", "HF": "HF drive", "GAIN": "Gain", "MASTER": "Master"}
# Letters of the pedals whose knobs are well known. The rest stay as printed.
PEDALS = {
    "808": {"O": "Overdrive", "T": "Tone", "L": "Level"}, "T9": {"O": "Overdrive", "T": "Tone", "L": "Level"},
    "KLN": {"G": "Gain", "T": "Treble", "O": "Output"}, "CENT": {"G": "Gain", "T": "Treble", "O": "Output"},
    "TMY": {"B": "Bass", "G": "Gain", "V": "Volume", "T": "Treble"},
    "KOT": {"V": "Volume", "T": "Tone", "D": "Drive"}, "BSB": {"G": "Gain", "T": "Tone", "V": "Volume"},
    "WHRAT": {"D": "Distortion", "F": "Filter", "V": "Volume"}, "DST": {"O": "Output", "D": "Distortion"},
    "MKIII": {"V": "Volume", "F": "Fuzz", "T": "Tone"}, "GEFF": {"V": "Volume", "F": "Fuzz"},
    "FFGE": {"V": "Volume", "F": "Fuzz"}, "TBEND": {"L": "Level", "A": "Attack"},
    "BMV3": {"V": "Volume", "T": "Tone", "S": "Sustain"}, "BMV5": {"V": "Volume", "T": "Tone", "S": "Sustain"},
    "BMRU": {"V": "Volume", "T": "Tone", "S": "Sustain"},
}
KNOB = re.compile(r"^([A-Z]{1,2}?)(\d+(?:\.\d+)?)$")


def key(name):
    name = re.sub(r"\s+D\s?I$", "", re.sub(r"\s+", " ", name).strip(), flags=re.I)
    return name.upper()


def pedal(code, tokens):
    known, out, seen = PEDALS.get(code, {}), [], set()
    for t in tokens:
        m = KNOB.match(t)
        if m and m[1] in seen:  # The other half of a double pedal.
            out.append("/")
            seen.clear()
        if m:
            seen.add(m[1])
        out.append(f"{known[m[1]]} {m[2]}" if m and m[1] in known else t)
    return " · ".join(out).replace(" · / · ", " / ")


def words(tokens):
    """VOL 4 TREBLE 7 ...: knobs in full. Returns what is left after them too."""
    out, i, names = [], 0, []
    while i < len(tokens) and tokens[i] in WORDS:
        if i + 1 < len(tokens) and re.fullmatch(r"[\d.]+", tokens[i + 1]):
            out.append([WORDS[tokens[i]], tokens[i + 1]])
            i += 2
        else:
            i += 1  # A knob of the other channel: named, without a value.
    names = [n for n, _ in out]
    if names.count("Volume") == 2:  # The Deluxe, by its columns.
        out[names.index("Volume")][0] = "Instrument volume"
        out[len(names) - 1 - names[::-1].index("Volume")][0] = "Mic volume"
    return out, tokens[i:]


def letters(tokens, known, codes):
    out, rest = [], []
    for i, t in enumerate(tokens):
        if t in codes and i:
            rest = tokens[i:]
            break
        m = KNOB.match(t)
        if t in FLAGS:
            out.append(["Switches", FLAGS[t]])
        elif m and m[1] in known:
            out.append([known[m[1]], m[2]])
        elif t == "M.53":
            out.append(["Middle", ".53 (as printed)"])
        elif t != "B":  # One Bass without a number.
            raise SystemExit(f"? {t} in {tokens}")
    # The -10 dB of the Imperial may come after the pedals.
    if rest and rest[-1] in FLAGS:
        out.append(["Switches", FLAGS[rest.pop()]])
    return out, rest


def rows(sheet, text):
    text = text.split("INFORMATION & LEGEND")[0]
    for line in text.splitlines():
        t = line.split()
        if sheet.startswith("PEDAL"):
            if not t or t[0] != "PEDAL" or t[1] not in ("MRSH", "KING", "IBNZ", "PRO", "KLN", "RMBL", "MRX"):
                continue
            at = next(i for i, x in enumerate(t) if i > 4 and re.fullmatch(r"[A-Z]\d+(\.\d+)?", x))
            yield key(" ".join(t[:at])), {"pedals": [[t[2], pedal(t[2], t[at:])]]}
            continue
        if "DI" not in t[4:] or not re.search(r"\d", " ".join(t[t.index("DI", 4) + 1:])):
            continue
        at = t.index("DI", 4)
        name, tail = t[:at], [x.upper() if x != "db" else x for x in t[at + 1:]]
        if name[0] not in ("FNDR", "BASS", "MRSH", "ORNG", "TK", "VX") or "|" in t:
            continue
        codes = [x for x in name if x in PEDALS or x in ("RDR", "GCA", "ZEN", "SCH", "PAG", "MIN", "BST", "TY", "KL", "KT")]
        if [x.lower() for x in tail[-2:]] == ["db", "boost"]:
            tail = tail[:-3]
        if tail[0] in WORDS:
            knobs, rest = words(tail)
            if codes and codes[-1] == "BST":
                name.remove("BST")  # The files leave it out.
                pedals = [["BST", "12 dB"]]
            elif codes:
                rest = rest[1:] if rest and rest[0] == codes[-1] else rest
                if codes[-1] == "BSB" and re.match(r"\d", rest[0]):
                    rest[0] = "G" + rest[0]  # Printed without its letter.
                pedals = [[codes[-1], pedal(codes[-1], rest)]]
            else:
                pedals = []
                if rest:
                    raise SystemExit(f"? {rest} in {line}")
        else:
            lead = name[:3] == ["TK", "IMP", "LD"]
            amp_codes = set(PEDALS) | {"RDR", "GCA", "ZEN"}
            knobs, rest = letters(tail, TK_LEAD if lead else AMP, amp_codes)
            pedals = []
            for x in rest:
                if x in amp_codes:
                    pedals.append([x, []])
                else:
                    pedals[-1][1].append(x)
            pedals = [[c, pedal(c, p)] for c, p in pedals]
        flags = [v for k, v in knobs if k == "Switches"]
        knobs = [k for k in knobs if k[0] != "Switches"] + ([["Switches", ", ".join(flags)]] if flags else [])
        yield key(" ".join(name)), {"knobs": knobs, "pedals": pedals}


def main():
    pdfs, library, out = map(pathlib.Path, sys.argv[1:])
    files = [p for p in library.rglob("*.nam") if "Amalgam" in str(p.relative_to(library))]
    cabinets = {(p.parent.name.strip(), p.stem.upper()) for p in library.rglob("*.wav")}
    done, used, missing = {}, set(), []
    for sheet, (version, folder) in SHEETS.items():
        path = pdfs / f"{sheet}.pdf"
        if not path.is_file():
            print("no está:", path.name)
            continue
        text = subprocess.run(["pdftotext", "-layout", path, "-"], capture_output=True, text=True, check=True).stdout
        found = {}
        for k, v in rows(sheet, text):
            found.setdefault(k, []).append(v)
        for c in CABS.get(sheet, []) + (list(PEDAL_AMPS.values()) if sheet.startswith("PEDAL") else []):
            if (folder, c.upper()) not in cabinets:
                print("IR que no está:", folder, "/", c)
        taken = 0
        for p in files:
            rel = str(p.relative_to(library))
            if (f"/{version}/" not in rel) if not sheet.startswith("PEDAL") else ("Pedal Set" not in rel):
                continue
            k = key(p.stem)
            # The Bassman calls its normal channel N in some files, NR in the sheet.
            want, nth, sure = NAMED.get((sheet, k), (re.sub(r"^(FNDR BLBM) N ", r"\1 NR ", k), 0, True))
            entry = None
            if p.stem.removesuffix(" DI") in PEDAL_AMPS and sheet.startswith("PEDAL"):
                entry = {"cabs": [PEDAL_AMPS[p.stem.removesuffix(" DI")]]}
            elif want in found and nth < len(found[want]):
                entry = dict(found[want][nth])
                used.add((sheet, want, nth))
                if not sure:
                    entry["as"] = want if nth == 0 else f"{want} (no. {nth + 1})"
                if CABS.get(sheet):
                    entry["cabs"] = CABS[sheet]
            if entry:
                entry["folder"] = folder
                done[f"{version}|{p.stem}"] = entry
                taken += 1
        left = [(k, i) for k, v in found.items() for i in range(len(v)) if (sheet, k, i) not in used]
        print(f"{sheet}: {sum(map(len, found.values()))} en la ficha, {taken} archivos", *(["sobran:", left] if left else []))
    for p in files:
        v = "A2" if "/A2/" in str(p) else "A1"
        if f"{v}|{p.stem}" not in done:
            print("sin ficha:", p.relative_to(library))
    out.write_text(json.dumps({"captures": done}, ensure_ascii=False, indent=1) + "\n")
    print(len(done), "capturas con ficha de", len(files))


main()
