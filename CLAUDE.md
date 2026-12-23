# CLAUDE.md

SUTGE Amp: NAM A1/A2 and IR guitar amplifier for one Raspberry Pi 5 with a
Pisound, written from scratch in Rust. The specification is
`docs/especificacion.md`; every requirement has a code and a way to check it.
Measurements go in `docs/mediciones.md`, open work in `docs/pendientes.md`.

- Docs in Spanish, code and commits in English. `main` is the only branch.
- The previous amplifier lives in `~/SUTGE` and is the one in use: never modify
  it. It is stopped only by its owner. Only one program can hold the Pisound.
- The output goes to an FRFR monitor: never play sound without telling the user.
- SUTGE 0.8 is the yardstick for sound, page and behaviour. The page
  (`assets/web.html`) is that page without TONE3000 or XRUNS in the header, with
  the INPUT and OUTPUT knobs labelled GAIN and MASTER,
  GAIN counted from the level of the capture (5 = as captured, 10 = the whole signal; no match button), an automatic gate icon button, and an automatic MASTER one (two values, with and without the stomp pedal, found again when knobs turn), a Level slider under each pedal drawing, beside their knobs (never a row below: the bar must not grow), a sound list that is heard while open (arrows, Done, Cancel; recents;
  single takes put away), a draggable EQ and a rebuilt Routing & levels,
  all asked for by the owner. Keep the look. Try it with `tools/page.sh`. The smart names of the library took the
  owner long to tune: compare `tests/page/names.js` before and after any page change. Ask before changing any of it.
- Modulation, analogue and tape echo and the reverbs are not those of 0.8: the
  owner found them artificial and asked to replace them (December 2026).
- What the makers say of each sound (`tools/sheets.py` → `sheets.json`, beside the library, never
  in the repository) is drawn as the front of the amplifier: knobs from 0 to 10 like GAIN and
  MASTER, technical data folded. Any new level or amount on the page uses that scale.
- Audio always starts off.
- `cargo test`, `cargo clippy`, `tools/compare.py`, `tools/parity.sh LIBRARY NAM_CORE_DIR`.
- Captures and IRs are commercial: never commit them or audio made from them.
- NAM Core is only a test reference. As few dependencies as possible.
- The audio thread never allocates, locks, logs or parses.
- The page since 2026-12-23 (third version, asked for by the owner): two zones. On the left the equipment as in a studio
  photograph (`updateExpandedArtwork`), and it never changes size; on the right one surface with the knobs, all flat and alike,
  and below them the chain, whose place is taken by `#bench` when a piece is touched. Cabinets are pictures
  (`assets/cabs`; the amplifiers and most cabinets are the user's drawings finished by `tools/art.py`, the rest still from `tools/cabs.py`), each the one that was recorded (`cabLook`): the cabinet of a combo is the combo
  itself with its own amplifier, and with another one a cabinet without panel. Green frame is on, red is off. Neutral greys only: the colour is that of the
  equipment. What is off is darkened, never faded. Switches say ON or OFF. Corners of 5 to 7 px, no pills. The picture of a
  sound is changed only from the library window; its level, for a pedal, in `#bench`. `header` and `main` have their own ground and ink (the wall). No folds or drop-downs in the information of a sound.
  Never write a hex for the page. Before: tag `antes-del-rediseno`, commits 149bb52 and 08e4c56. The owner uses a Surface.
