#!/usr/bin/env bash
# Install SUTGE Amp as the amplifier that starts with the Pi, or go back.
#   tools/install.sh        build, check on the real card, install and start
#   tools/install.sh back   stop it and return to the previous SUTGE
# Run it as your normal user; it asks for sudo. The previous SUTGE is only
# switched off: nothing of it is changed or removed.
set -euo pipefail
[[ $EUID != 0 ]] || { echo "Ejecútalo como usuario normal, sin sudo"; exit 1; }
cd "$(dirname "$0")/.."
bin=/usr/local/bin/sutge-amp
unit=/etc/systemd/system/sutge-amp.service
exists() { [[ $(systemctl list-unit-files --no-legend "$1" | wc -l) != 0 ]]; }

back() {
  sudo systemctl disable --now sutge-amp.service 2>/dev/null || true
  if exists sutge.service; then
    sudo systemctl enable --now sutge.service
    echo "Has vuelto al SUTGE anterior."
  fi
}
if [[ ${1:-} == back ]]; then back; exit; fi
[[ $# == 0 ]] || { echo "Uso: tools/install.sh [back]"; exit 1; }

if [[ -x ~/.cargo/bin/cargo ]]; then ~/.cargo/bin/cargo build --release; fi
sudo install -m 755 target/release/sutge "$bin.new"

# Try it on the real card, muted, with the same rights that it will have.
# Whatever was running comes back if it fails.
running=""
for s in sutge-amp sutge; do
  if systemctl is-active --quiet "$s"; then running=$s; sudo systemctl stop "$s"; fi
done
# As the service does. Building has just filled the memory, so it matters here.
still() { sudo sysctl -q "vm.compact_unevictable_allowed=$1" "vm.compaction_proactiveness=$2" || true; }
still 0 0
echo "Comprobando el audio en silencio, alrededor de un minuto..."
if ! sudo systemd-run --quiet --wait --pipe --collect -p "User=$(id -un)" \
  -p SupplementaryGroups=audio -p LimitRTPRIO=80 -p LimitMEMLOCK=infinity -p UMask=0077 \
  "$bin.new" check; then
  echo "No supera la comprobación: no se instala y todo queda como estaba."
  sudo rm -f "$bin.new"
  still 1 20
  [[ -z $running ]] || sudo systemctl start "$running"
  exit 1
fi

sudo mv "$bin.new" "$bin"
sed "s/@USER@/$(id -un)/" tools/sutge-amp.service | sudo tee "$unit" >/dev/null
# The Pisound button: what its gestures call. The gestures stay as they are.
if exists pisound-btn.service; then
  sudo install -m 755 tools/button.sh /usr/local/bin/sutge-button
  for a in stomp next identify audio hotspot shutdown; do
    sudo ln -sfn sutge-button "/usr/local/bin/sutge-button-$a"
  done
fi
sudo systemctl daemon-reload
if exists sutge.service; then sudo systemctl disable --now sutge.service; fi
sudo systemctl enable sutge-amp.service
sudo systemctl restart sutge-amp.service

# It answers and has real-time priority. It stays silent until you turn it on.
for _ in {1..60}; do
  if s=$(curl -s --noproxy '*' --max-time 2 http://127.0.0.1/api/status) && [[ $s == *'"telemetry"'* ]]; then
    [[ $s == *'"realtime":true'* ]] || echo "Aviso: sin prioridad de tiempo real"
    echo "Listo, en silencio hasta que lo enciendas: http://$(hostname).local"
    exit 0
  fi
  sleep .25
done
echo "SUTGE Amp no ha arrancado. Últimos mensajes:"
journalctl -u sutge-amp.service -n 15 --no-pager || true
back
exit 1
