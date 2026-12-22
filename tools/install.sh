#!/usr/bin/env bash
# Install SUTGE Amp as the amplifier that starts with the Pi, or go back.
#   tools/install.sh        build, install and start SUTGE Amp
#   tools/install.sh back   stop it and return to the previous SUTGE
# Run it as your normal user; it asks for sudo. The previous SUTGE is only
# switched off: nothing of it is changed or removed.
set -euo pipefail
[[ $EUID != 0 ]] || { echo "Ejecútalo como usuario normal, sin sudo"; exit 1; }
cd "$(dirname "$0")/.."
unit=/etc/systemd/system/sutge-amp.service
old=$(systemctl list-unit-files --no-legend sutge.service | wc -l)

back() {
  sudo systemctl disable --now sutge-amp.service 2>/dev/null || true
  if [[ $old != 0 ]]; then
    sudo systemctl enable --now sutge.service
    echo "Has vuelto al SUTGE anterior."
  fi
}
if [[ ${1:-} == back ]]; then back; exit; fi
[[ $# == 0 ]] || { echo "Uso: tools/install.sh [back]"; exit 1; }

if [[ -x ~/.cargo/bin/cargo ]]; then ~/.cargo/bin/cargo build --release; fi
sudo install -m 755 target/release/sutge /usr/local/bin/sutge-amp.new
sudo mv /usr/local/bin/sutge-amp.new /usr/local/bin/sutge-amp
sed "s/@USER@/$(id -un)/" tools/sutge-amp.service | sudo tee "$unit" >/dev/null
sudo systemctl daemon-reload
if [[ $old != 0 ]]; then sudo systemctl disable --now sutge.service; fi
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
