#!/bin/sh
# Starting at login on Linux (XDG autostart), with the real app (D-13). Run by inside.sh.
#   sh tests/linux/autostart.sh ./target/release/wilive
# Its own config folder (XDG_CONFIG_HOME), so nothing outside the test is touched.
set -eu
APPBIN=$(readlink -f "$1")
export XDG_CONFIG_HOME=$(mktemp -d)
F=$XDG_CONFIG_HOME/autostart/wilive.desktop
fails=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fails=$((fails + 1)); }
check() { if eval "$2"; then ok "$1"; else bad "$1"; fi; }
st() { "$APPBIN" --autostart "${1:-status}"; }
mt() { date -r "$F" +%s%N 2>/dev/null || echo none; }
launch() { # home: the app as a person starts it, in a session, stopped once it listens
  ( WILIVE_HOME=$1 dbus-run-session -- "$APPBIN" >/dev/null 2>&1 & echo $! > /tmp/al.pid ) ; P=$(cat /tmp/al.pid)
  i=0; while [ $i -lt 120 ] && ! grep -q "listening on port" "$1/wilive.log" 2>/dev/null; do sleep 0.25; i=$((i+1)); done
  sleep 1; pkill -f "^$APPBIN\$" 2>/dev/null || true; kill $P 2>/dev/null || true; sleep 0.5
}
setting() { python3 -c "import json,sys;print(json.load(open(sys.argv[1]))[sys.argv[2]])" "$1/settings.json" "$2"; }

check "status with nothing written is Off" '[ "$(st)" = Off ]'
check "on -> On" '[ "$(st on)" = On ]'
check "the entry starts this program, quoted" 'grep -qx "Exec=\"$APPBIN\"" "$F"'
T=$(mt); sleep 1.1
check "on again writes nothing" '[ "$(st on)" = On ] && [ "$(mt)" = "$T" ]'
check "off -> Off and the file is gone" '[ "$(st off)" = Off ] && [ ! -e "$F" ]'
check "off again is harmless" '[ "$(st off)" = Off ]'

H1=$(mktemp -d); launch "$H1"
check "first launch turns it on and records it" '[ -e "$F" ] && [ "$(setting $H1 start_at_login)" = True ] && [ "$(setting $H1 autostart_written)" = True ]'
T=$(mt); sleep 1.1; launch "$H1"
check "an ordinary launch writes nothing" '[ "$(mt)" = "$T" ]'

sed -i 's/X-GNOME-Autostart-enabled=true/X-GNOME-Autostart-enabled=false/' "$F"   # GNOME's Startup Applications "off"
check "turned off in the desktop's settings reads UserOff" '[ "$(st)" = UserOff ]'
T=$(mt); sleep 1.1; launch "$H1"
check "a launch respects the desktop's off (no write, switch off)" '[ "$(mt)" = "$T" ] && [ "$(setting $H1 start_at_login)" = False ]'
check "turning it on in Wi-Live clears the desktop's off" '[ "$(st on)" = On ] && grep -q "X-GNOME-Autostart-enabled=true" "$F"'
printf 'Hidden=true\n' >> "$F"
check "Hidden=true (XDG's off) reads UserOff" '[ "$(st)" = UserOff ]'
st on >/dev/null

H2=$(mktemp -d); launch "$H2"; rm -f "$F"   # removed outside Wi-Live
launch "$H2"
check "an entry removed outside Wi-Live stays removed" '[ ! -e "$F" ] && [ "$(setting $H2 start_at_login)" = False ]'
launch "$H2"
check "and stays removed on later launches" '[ ! -e "$F" ]'

st on >/dev/null; sed -i 's|^Exec=.*|Exec="/opt/old place/wilive"|' "$F"   # a moved or reinstalled copy's entry
check "an entry for another copy reads Stale" '[ "$(st)" = Stale ]'
H3=$(mktemp -d); launch "$H3"
check "a launch repoints a stale entry to this copy" 'grep -qx "Exec=\"$APPBIN\"" "$F"'
python3 -c "import json,sys;p=sys.argv[1]+'/settings.json';s=json.load(open(p));s['start_at_login']=False;json.dump(s,open(p,'w'))" "$H3"
launch "$H3"
check "switched off in Wi-Live: a launch removes exactly its file" '[ ! -e "$F" ]'

st on >/dev/null; T=$(mt); H4=$(mktemp -d)
( WILIVE_HOME=$H4 WILIVE_NO_AUTOSTART=1 dbus-run-session -- "$APPBIN" >/dev/null 2>&1 & ); sleep 5; pkill -f "^$APPBIN\$" || true
check "WILIVE_NO_AUTOSTART touches nothing" '[ "$(mt)" = "$T" ]'
st off >/dev/null

[ $fails = 0 ] && echo "ok   starting at login: every rule holds" || { echo "FAIL starting at login: $fails failed"; exit 1; }
