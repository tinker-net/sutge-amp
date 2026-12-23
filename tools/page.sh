#!/usr/bin/env bash
# Try the page against a silent server with its own data. Needs node.
#   tools/page.sh LIBRARY [SUTGE]
set -euo pipefail
cd "$(dirname "$0")/.."
library=$(realpath "$1"); bin=${2:-target/release/sutge}
# Hard links, on the same disk: nothing is copied and nothing of yours changes.
data=$(mktemp -d "$(dirname "$library")/page-test.XXXXXX")
cp -al "$library" "$data/library"
[[ ! -f $(dirname "$library")/sheets.json ]] || cp "$(dirname "$library")/sheets.json" "$data/"
"$bin" serve --mute --port 8098 --data "$data" --adopt "$data" --device null >"$data/log" 2>&1 &
server=$!
trap 'kill $server 2>/dev/null; wait $server 2>/dev/null; rm -rf "$data"' EXIT
sleep 2
node tests/page/page.js assets/web.html http://localhost:8098 audio
