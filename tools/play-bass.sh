#!/usr/bin/env bash
# Listening test with a bass. Two sounds: 1 clean and 2 driven, each with a pedal.
# Real-time priority needs sudo. Extra options go at the end.
set -euo pipefail
lib=~/.local/share/sutge/library
amps="$lib/Amps/Amalgam Audio/A1/Marshall Super Bass 1968"
ir="$lib/IRs/York Audio/KW 412 M25-SH/Mixes/Mono Mixes/YA KW 412 M25 Mix 01.wav"
pedal="$lib/Pedals/Amalgam Pedal Set I/PEDAL IBNZ 808 Drive BAL.nam"
exec ${SUDO-sudo} "$(dirname "$0")/../target/release/sutge" play \
  --amp "$amps/BASS MRSH SB100 I Clean BAL DI.nam" --pedal "$pedal" --ir "$ir" \
  --amp "$amps/BASS MRSH SB100 I Crunch BAL DI.nam" --pedal "$pedal" --ir "$ir" \
  "$@"
