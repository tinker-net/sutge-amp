#!/usr/bin/env bash
# Compare every capture in a library with NeuralAmpModelerCore.
# Usage: tools/parity.sh LIBRARY NAM_CORE_DIR [WORKDIR]
set -euo pipefail
lib=$1 core=$2 work=${3:-$(mktemp -d)}
here=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$work"
if [[ ! -x $work/core_reference ]]; then
  mapfile -t src < <(find "$core/NAM" -name '*.cpp' -o -name '*.c')
  mkdir -p "$work/obj"
  flags=(-std=c++20 -O3 -DNDEBUG -mcpu=cortex-a76 -DNAM_SAMPLE_FLOAT -I"$core" -I"$core/Dependencies/eigen" -I"$core/Dependencies/nlohmann")

  printf '%s\0' "${src[@]}" "$here/tools/core_reference.cpp" |
    xargs -0 -P3 -I{} sh -c 'o=$1/$(echo "$2" | tr / _).o; shift 2; exec g++ "$@" -c -o "$o"' _ "$work/obj" {} "${flags[@]}" {}
  g++ "$work"/obj/*.o -o "$work/core_reference"
fi
python3 - "$work" <<'PY'
import array, math, random, sys
random.seed(1); r = 48000; x = array.array('f')
for i in range(r):  # plucked notes from quiet to hot, plus noise
    t = i / r; n = int(t * 5); u = t * 5 - n; f = [82.4, 110, 196, 329.6, 659.3][n]; a = [.03, .1, .3, .6, .9][n]
    x.append(a * math.exp(-2 * u) * sum(math.sin(2 * math.pi * f * k * t) / k for k in range(1, 6)) / 1.6 + 1e-4 * random.gauss(0, 1))
x.tofile(open(sys.argv[1] + '/in.f32', 'wb'))
PY
find "$lib" -name '*.nam' -print0 | xargs -0 grep -lZ SlimmableContainer | tr '\0' '\n' | sort > "$work/a2"
find "$lib" -name '*.nam' | sort > "$work/all"
{ sed 's/^/full\t/' "$work/all"; sed 's/^/lite\t/' "$work/a2"; } > "$work/list"
for i in 0 1 2; do
  mkdir -p "$work/out$i"
  awk -v i=$i 'NR % 3 == i' "$work/list" | "$work/core_reference" "$work/in.f32" "$work/out$i" > "$work/ref$i" &
done
wait
cat "$work"/ref? > "$work/ref"
"$here/target/release/sutge" parity "$work/in.f32" "$work/ref"
