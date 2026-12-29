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
  GAIN counted from the level of the capture (5 = as captured, 10 = the whole signal; no match button), an automatic gate icon button, and an automatic MASTER one (two values, with and without the stomp pedal, found again when knobs turn), a Level slider under each pedal drawing, beside their knobs (never a row below: the bar must not grow), a sound list that is heard while open (arrows; recents; favorites;
  single takes put away), a draggable EQ and a rebuilt Routing & levels,
  all asked for by the owner. Keep the look. Try it with `tools/page.sh`. The smart names of the library took the
  owner long to tune: compare `tests/page/names.js` before and after any page change. Ask before changing any of it.
- Modulation, analogue and tape echo and the reverbs are not those of 0.8: the
  owner found them artificial and asked to replace them (December 2026).
- What the makers say of each sound (`tools/sheets.py` → `sheets.json`, beside the library, never
  in the repository) is drawn as the front of the amplifier: knobs from 0 to 10 like GAIN and
  MASTER, technical data folded. Any new level or amount on the page uses that scale.
- Audio always starts off.
- A preset may have up to four scenes (`Scenes` in `src/amp.rs`, `/api/scene`): each a whole sound, saved inside
  its preset in `presets.json`, called after its amplifier. `presets` always holds the one in use, and every edit is its own.
- `cargo test`, `cargo clippy`, `tools/compare.py`, `tools/parity.sh LIBRARY NAM_CORE_DIR`.
- Captures and IRs are commercial: never commit them or audio made from them.
- NAM Core is only a test reference. As few dependencies as possible.
- The audio thread never allocates, locks, logs or parses.
- The page since 2026-12-24 (asked for by the owner): above, the equipment as in a studio photograph
  (`updateExpandedArtwork`); below, the route (`updateSignalRail`), a box for each piece with its lamp, name, sound,
  information and ×, and under it the knobs and effects. A box, or the + of an empty place, opens `#bench` hanging from it:
  the sounds of that piece (`drawPiece`) and, with the arrow back, the equipment (`drawGear`: search, recent, favorites,
  the cabinets of the amplifier). The library window only looks after the files and the pictures. `#rigPanel` is never
  shown: it holds the values of the chain. The EQ is switched on only by its own switch.
- Cabinets are pictures (`assets/cabs`; all the user's own drawings, finished by `tools/art.py`), each the one that was recorded (`cabLook`): the cabinet of a combo
  is the combo itself with its own amplifier, and with another one a cabinet without panel. Two microphones of one
  cabinet are drawn once with one amplifier. Their colours and proportions are not retouched; look at the edges enlarged
  on grey before showing them. One soft light behind the whole chosen rig, never a frame around a drawing.
- Neutral greys only: the colour is that of the equipment. What is off is darkened, never faded. The buttons above are
  thin rings, and the chosen preset a filled one. `header` and `main` have their own ground and ink (the wall). No folds
  or drop-downs in the information of a sound. Never write a hex for the page. Before: tag `antes-del-rediseno`.
  The owner uses a Surface.
