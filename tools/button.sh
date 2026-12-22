#!/bin/bash
# What each gesture of the Pisound button does, by the name it is called with.
# /etc/pisound.conf says which is which. Runs as root, from pisound-btn.
set -euo pipefail
action="${0##*/}"; action="${action#sutge-button-}"
source /usr/local/pisound/scripts/common/common.sh
# In /run only root can create it: elsewhere, one run by hand as another user
# left a file that the button could no longer open.
exec 9>/run/sutge-button.lock
flock -w 50 9
api=http://127.0.0.1/api
post(){ curl --noproxy '*' --silent --show-error --fail-with-body --max-time 50 -X POST -H 'X-STG: 1' "$api/$1?compact=1"; }
status(){ curl --noproxy '*' --silent --show-error --fail --max-time 10 "$api/button-status"; }
flashes(){ local n="$1"; [[ "$n" =~ ^[1-4]$ ]] || return 1; for ((i=0;i<n;i++)); do flash_leds 10; sleep .60; done; }
unlock(){ flock -u 9; exec 9>&-; }
preset(){ python3 -c 'import json,sys; s=json.load(sys.stdin); print(s["active"] or s["settings"]["last"])'; }
case "$action" in
 stomp) log "SUTGE: single click / assigned Stomp"; if ! result=$(post stomp); then log "SUTGE stomp failed: $result"; exit 1; fi; enabled=$(python3 -c 'import json,sys; s=json.load(sys.stdin); p=s["presets"][s["active"] or s["settings"]["last"]]; target=p.get("stomp_target","nam1"); print(int(p["nam1_enabled"] if target=="nam1" else next(v["enabled"] for v in p["pedals"] if v["id"]==target)))' <<<"$result"); log "SUTGE: Stomp enabled=$enabled"; unlock; if [[ "$enabled" == 1 ]]; then flash_leds 15; else flash_leds 5; fi ;;
 next) post next >/dev/null; unlock; flash_leds 10 ;;
 identify) result=$(status); n=$(preset <<<"$result"); unlock; (flashes "$n") </dev/null >/dev/null 2>&1 & ;;
 audio) result=$(post audio-toggle); running=$(python3 -c 'import json,sys; s=json.load(sys.stdin); print(int(s["running"] and s["active"] is not None))' <<<"$result"); unlock; if [[ "$running" == 1 ]]; then flash_leds 20; else flash_leds 5; fi ;;
 hotspot)
   # Network switching has a separate lock; never block audio controls behind it.
   unlock; flash_leds 10
   if nmcli connection show SUTGE-fallback >/dev/null 2>&1; then
      if ! result=$(/usr/local/bin/sutge-hotspot-toggle); then log "SUTGE network switch failed"; flash_leds 5; exit 1; fi
      log "SUTGE network switch: $result"
      case "$result" in
       wifi) flash_leds 40 ;;
       restored) flash_leds 40; sleep .3; flash_leds 200 ;;
       hotspot) flash_leds 200 ;;
      esac
   else
      /usr/local/pisound/scripts/pisound-btn/toggle_wifi_hotspot.sh
   fi ;;
 shutdown) exec /usr/local/pisound/scripts/pisound-btn/shutdown.sh ;;
 *) exit 2 ;;
esac
