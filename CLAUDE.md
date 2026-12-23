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
- The page since 2026-12-23 (redesign asked for by the owner): no frames or cards. The chain is a cable from top to bottom
  on the left, effects where the sound meets them. The equipment is the front line (`updateExpandedArtwork`): pedals on the
  floor, a head on its cabinet, cabinets drawn by `cabSvg` from the name of the IR. Touching a piece opens `#bench` beside
  the chain, with its sounds or the knobs of the effect; again closes it. Tone and levels on the right. All knobs flat and
  alike. Colours are a ground, an ink and an accent (`tones`; `--n5`…`--n85` are mixtures of the two): never write a hex
  for the page. Not brown, not amber. Before: tags `antes-del-rediseno` and commit 149bb52. The owner uses a Surface.
