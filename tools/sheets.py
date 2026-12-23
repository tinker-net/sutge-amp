#!/usr/bin/env python3
"""Turn the sheets of Amalgam and the manuals of York Audio (PDF) into the data
that the page shows of each capture and each IR.

  tools/sheets.py LIBRARY OUTPUT.json PDF_FOLDER...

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
# York Audio: folder of the pack -> its manual, and what was captured.
YORK = {
    "BMAN 410 P10Q": ("York Audio BMAN 410 P10Q Manual", "1960 Fender Tweed Bassman 4×10, original Jensen P10Q alnico"),
    "DXVB 112": ("YA DXVB Manual", "1966 Fender Blackface Deluxe Reverb, original 12-inch Oxford"),
    "FTWN 212 D120": ("York Audio FTWN 212 D120 Manual", "1971 Fender Twin Reverb, original JBL D120F"),
    "KW 412 M25-SH": ("York Audio KW 412 M25-SH Manual", "Scott Henderson's Kerry Wright 4×12, Celestion M25 Greenback"),
    "MES 212 V30": ("York Audio MES 212 V30 Limited Version Manual", "Mesa Rectifier 2×12 horizontal, English 70 W Celestion Vintage 30"),
    "MTCH 212 ESD-V2": ("York Audio MTCH 212 ESD-V2 Manual", "Matchless ESD 2×12, Celestion M25 and H30 made for it"),
    "ORNG 412 V30": ("York Audio ORNG 412 V30 Manual", "2006 Orange PPC412, original Celestion Vintage 30"),
    "VX30 212 BLUE": ("York Audio VX30 212 BLUE Manual", "1994 Vox AC30/6 TB, original Celestion Alnico Blue"),
}
MICS = {
    "57": "Shure SM57", "57m": "Shure SM57 (modern)", "57v": "Shure SM57 Unidyne III (vintage)", "58": "Shure SM58",
    "SM7": "Shure SM7", "421": "Sennheiser MD421", "421m": "Sennheiser MD421 (modern)", "421v": "Sennheiser MD421 (vintage)",
    "906": "Sennheiser e906", "i5": "Audix i5", "M69m": "Beyerdynamic M69 (modern)", "M69v": "Beyerdynamic M69 (vintage)",
    "121": "Royer R-121", "160": "Beyerdynamic M160", "313": "Shure KSM313", "4119": "STC / Coles 4119", "N22": "AEA Nuvo N22",
    "E22": "Josephson e22S", "F47": "Neumann FET 47", "U47": "Telefunken U47", "U67": "ADK U67", "U87": "Dachman U87i",
    "T49": "Neumann TLM 49", "184": "Neumann KM 184", "414": "AKG C414",
    "REAR": "Telefunken U47 behind the cabinet",
}
AMBIENT = {"ROOM": "Telefunken U47 in the room", "REAR": "Telefunken U47 behind the cabinet",
           "SIDE": "Telefunken U47 at the side", "SUM": "AEA Nuvo N22, sum",
           "RMS": "AEA R88 stereo, small room", "RML": "AEA R88 stereo, large room"}
PLACES = {"CE": "Edge of the cap: bright, more attack", "CNT": "Centre of the cap: bright, more attack",
          "CN": "Middle of the cone", "CNE": "Edge of the cone", "OA": "Off-axis",
          "FCN": "Fredman technique, centre", "FOA": "Fredman technique, off-axis"}
# Mixes that the manuals describe without a list of microphones.
SPECIAL = {
    "FRED": {"mics": ["Shure SM57", "Shure SM57"], "note": "Fredman technique"},
    "JA": {"note": "Made for Jim Adkins, of Jimmy Eat World"},
    "BMAY": {"note": "After the tones of a truly “Royal” player"},
    "EDGY": {"note": "After tones that “YOU TOO” will enjoy"},
}
# What Scott Henderson says of his own placements, always with an SM57.
HENDERSON = {"1": "The darkest of the nine", "2": "In the cone, right beside the dust cap", "5": "On the seam of dust cap and cone",
             "8": "His favourite: in the dust cap, just before the cone", "9": "The brightest of the nine",
             "DRK": "Fat, for the guitar tone at 10 with a bright pedal"}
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


def read(folders, name):
    path = next((f / f"{name}.pdf" for f in folders if (f / f"{name}.pdf").is_file()), None)
    if not path:
        print("no está:", name)
        return None
    return subprocess.run(["pdftotext", "-layout", path, "-"], capture_output=True, text=True, check=True).stdout


def mixes(text):
    """{(speaker, "Mix 01"): entry}. Only the Matchless has lists by speaker."""
    out, speaker = {}, ""
    for line in map(str.strip, text.splitlines()):
        head = re.match(r"^(BLND|H30|M25)\b(?!.*Celestion)", line)
        if head and not line.startswith("M25 speaker"):
            speaker = {"BLND": "BLND", "H30": "H", "M25": "M"}[head[1]]
        m = re.match(r"^(Mix \d+|STM \d+) ?- (.+?)(?: \(Created by (.+)\))?$", line)
        if not m:
            continue
        entry, mics = {}, []
        for x in m[2].split(" + "):
            on = re.match(r"^([HM]) (.+)$", x)
            code, note = (on[2] if on else x), ""
            if code == "M59m":  # No such microphone in the pack.
                code, note = "M69m", " (printed as M59m)"
            if code in MICS:
                mics.append(MICS[code] + note + (f", on the {'H30' if on[1] == 'H' else 'M25'}" if on else ""))
            elif re.fullmatch(r"Mix \d+|(Small|Large) Room", x):
                mics.append(x)
            else:
                raise SystemExit(f"? {x} in {line}")
        entry["mics"] = mics
        if m[3]:
            entry["by"] = m[3]
        if m[1] == "Mix 01" and "recommend starting with Mix 01" in text.replace("\n", " "):
            entry["note"] = "Where the maker suggests starting"
        out[speaker, m[1]] = entry
    return out


def single(name):
    """One microphone in one place, by the end of its name."""
    m = re.match(r"^(?:([HM]) )?(ROOM|REAR|SIDE|SUM|RMS|RML)[ -]?(\d?)([LR]?)$", name)
    if m:
        side = {"L": "Left side", "R": "Right side"}.get(m[4])
        return {"mics": [AMBIENT[m[2]]], **({"place": side} if side else {}), **({"on": m[1]} if m[1] else {})}
    m = re.match(r"^(?:([HM]) )?(\w+)-(?:(\d)|([A-Z]+))(?: (\w))?$", name)
    if not m or m[2] not in MICS or (m[4] and m[4] not in PLACES):
        return None
    place = PLACES[m[4]] if m[4] else f"Sweet spot {m[3]}. The number does not mean brighter or darker"
    if m[4] == "OA" and m[5] and m[5] in "ABC":
        place = "Off-axis, towards the cone"
    return {"mics": [MICS[m[2]]], "place": place, **({"on": m[1]} if m[1] else {})}


def york(folders, library):
    done = {}
    for folder, (manual, cab) in YORK.items():
        text = read(folders, manual)
        if not text:
            continue
        listed, used, left, count = mixes(text), set(), [], 0
        for p in library.glob(f"IRs/York Audio/{folder}/**/*.wav"):
            name = re.sub(r"^YA \w+ \d+ (?:(?:D120|ESD|P10Q|V30|BLU|M25) )?", "", p.stem)
            m = re.match(r"^(?:(BLND|[HM]) )?((?:Mix|STM) (\w+))(?: \d)?(?:\.([LR]))?$", name)
            sh = re.match(r"^SH 57-(\w+)$", name)
            if m and (m[1] or "", m[2]) in listed:
                used.add((m[1] or "", m[2]))
                entry = dict(listed[m[1] or "", m[2]])
                if m[4]:
                    entry["place"] = {"L": "Left side", "R": "Right side"}[m[4]] + ". Goes with the other one"
                if m[1] in ("H", "M"):
                    entry["on"] = m[1]
            elif m and m[3] in SPECIAL:
                entry = dict(SPECIAL[m[3]])
            elif sh:
                entry = {"mics": [MICS["57"]], "place": HENDERSON.get(sh[1], "From 1, dark, to 9, bright"), "note": "Placed by Scott Henderson"}
            else:
                entry = single(name)
            if not entry:
                left.append(p.stem)
                continue
            if name == "U67-1" and folder.startswith("KW"):
                entry["note"] = "Scott Henderson likes it for a vintage Strat tone"
            if "on" in entry:
                entry["on"] = {"H": "Celestion H30", "M": "Celestion M25"}[entry["on"]]
            done[p.stem] = {"cab": cab, **entry}
            count += 1
        print(f"{folder}: {len(listed)} mezclas en el manual, {count} archivos", *(["sin leer:", left] if left else []),
              *(["mezclas que no están:", sorted(set(listed) - used)] if set(listed) - used else []))
    return done


def main():
    library, out, *folders = map(pathlib.Path, sys.argv[1:])
    files = [p for p in library.rglob("*.nam") if "Amalgam" in str(p.relative_to(library))]
    cabinets = {(p.parent.name.strip(), p.stem.upper()) for p in library.rglob("*.wav")}
    done, used, missing = {}, set(), []
    for sheet, (version, folder) in SHEETS.items():
        text = read(folders, sheet)
        if not text:
            continue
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
    irs = york(folders, library)
    out.write_text(json.dumps({"captures": done, "irs": irs}, ensure_ascii=False, indent=1) + "\n")
    print(len(done), "capturas con ficha de", len(files), "y", len(irs), "IR")


main()
