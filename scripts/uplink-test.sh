#!/usr/bin/env bash
# End-to-end check of the connection to a service-provider hub, against
# scripts/fake-hub.py (the real hub is a separate product).
#   scripts/uplink-test.sh server/target/release/notiflag-server
set -euo pipefail
BIN="${1:?path to the notiflag-server binary}"
here="$(cd "$(dirname "$0")" && pwd)"
work=$(mktemp -d)
cleanup() { kill $(jobs -p) 2>/dev/null || true; rm -rf "$work"; }
trap cleanup EXIT

HUB=http://127.0.0.1:18080
INST=http://127.0.0.1:18081
HUB_TOKEN=sbh_test-token-0123456789abcdef0123456789
IA=customer-admin-token-0123456789abcdef01
IC=customer-client-token-0123456789abcdef0

up() { for _ in $(seq 1 30); do curl -fsS "$1" >/dev/null 2>&1 && return 0; sleep 1; done; echo "FAIL $1 did not start"; exit 1; }
inst() { curl -fsS -H "Authorization: Bearer $IA" -H 'Content-Type: application/json' "$@"; }
desktop() { curl -fsS -H "Authorization: Bearer $IC" "$INST/api/client/state?user=anna&computer=${1:-PC-ACME-01}&version=9.9.9"; }
report() { cat "$work/report.json" 2>/dev/null || true; }
send() { printf '%s' "$1" > "$work/messages.json.tmp" && mv "$work/messages.json.tmp" "$work/messages.json"; }
logs() { echo "--- server log"; tail -n 20 "$work/server.log"; }
expect() { if printf '%s' "$2" | grep -q -- "$3"; then echo "ok   $1"; else echo "FAIL $1"; echo "     got: $2"; logs; exit 1; fi; }
refuse() { if printf '%s' "$2" | grep -q -- "$3"; then echo "FAIL $1"; echo "     got: $2"; logs; exit 1; else echo "ok   $1"; fi; }
eventually() {
  local out=""
  for _ in $(seq 1 "$1"); do
    out=$(eval "$3" 2>&1 || true)
    if printf '%s' "$out" | grep -q -- "$4"; then echo "ok   $2"; return 0; fi
    sleep 1
  done
  echo "FAIL $2"; echo "     got: $out"; logs; exit 1
}
setting() {
  local current; current=$(inst "$INST/api/admin/settings")
  inst -X PUT "$INST/api/admin/settings" -d "$(printf '%s' "$current" | sed "s/\"$1\":\"[a-z]*\"/\"$1\":\"$2\"/")" >/dev/null
}

send '[]'
python3 -I "$here/fake-hub.py" --port 18080 --token "$HUB_TOKEN" --dir "$work" &
ADMIN_TOKEN=$IA CLIENT_TOKEN=$IC HUB_URL=$HUB HUB_TOKEN=$HUB_TOKEN DATABASE_PATH="$work/server.sqlite" LISTEN_ADDR=127.0.0.1:18081 \
  "$BIN" >"$work/server.log" 2>&1 &
up "$INST/health"

expect "connection is announced" "$(curl -fsS "$INST/api/meta")" '"uplink":true'
# The server's own version, so a version bump does not break the test.
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' "$(dirname "$0")/../server/Cargo.toml")
eventually 15 "server reports to the hub" report "\"version\":\"$VERSION"
eventually 10 "server sees the connection" "inst $INST/api/admin/uplink" '"last_ok":[0-9]'

desktop >/dev/null
eventually 5 "computer list shows the desktop with its client version" "inst $INST/api/admin/computers" '"version":"9.9.9"'
send '[]'   # new revision: makes the server report again right away
eventually 10 "hub receives the computer list" report '"computer":"pc-acme-01"'
refuse "hub does not receive user names" "$(report)" 'anna'

send '[{"id":"m1","title":"Provider outage","message":"Mail is down","severity":"error","status":"active","teams":[]}]'
eventually 10 "hub message reaches the desktops" desktop "Provider outage"
expect "service provider is recorded as publisher" "$(inst "$INST/api/admin/incidents")" '"created_by":"hub:Test hub"'
eventually 10 "active message is reported back" report '"title":"Provider outage"'
expect "hub learns the message is shown" "$(report)" '"id":"m1","state":"shown"'

send '[{"id":"m1","title":"Provider outage","message":"Mail is down","severity":"error","status":"resolved","teams":[]}]'
eventually 10 "all-clear reaches the desktops" desktop '"status":"resolved"'

finance=$(inst -X POST "$INST/api/admin/teams" -d '{"name":"Finance","targets":["host:PC-FIN-*"]}' | jq -r .id)
inst -X POST "$INST/api/admin/teams" -d '{"name":"Works council","targets":["host:PC-*"]}' >/dev/null
send '[]'
sleep 2
expect "a new group is not shared" "$(report | jq -c .teams)" '^\[\]$'
inst -X PUT "$INST/api/admin/teams/$finance" -d '{"name":"Finance","targets":["host:PC-FIN-*"],"shared":true}' >/dev/null
eventually 10 "only shared notification groups are reported" "report | jq -c .teams" '^\["Finance"\]$'
expect "a change without the field keeps it shared" "$(inst -X PUT "$INST/api/admin/teams/$finance" -d '{"name":"Finance","targets":["host:PC-FIN-*"]}')" '"shared":true'
send '[{"id":"r1","title":"For the council","message":"","severity":"error","status":"active","teams":["Works council"]},
       {"id":"r2","title":"No such group","message":"","severity":"error","status":"active","teams":["Nope"]},
       {"id":"r3","title":"For two groups","message":"","severity":"error","status":"active","teams":["Finance","Works council"]}]'
states() { report | jq -c '[.states[]|select(.id|startswith("r"))|[.id,.state,.rejected]]|sort'; }
eventually 10 "refused groups are reported, unknown ones the same way" states \
  '^\[\["r1","rejected",\["Works council"\]\],\["r2","rejected",\["Nope"\]\],\["r3","shown",\["Works council"\]\]\]$'
refuse "a message to a group that is not shared is not shown to anyone" "$(desktop PC-ACME-01; desktop PC-FIN-07)" "For the council\|No such group"
refuse "it is not kept on the server either" "$(inst "$INST/api/admin/incidents")" "For the council"
expect "the shared group gets its message" "$(desktop PC-FIN-07)" "For two groups"
refuse "the other group does not" "$(desktop PC-ACME-01)" "For two groups"
refuse "names of other groups never leave the server" "$(report | jq -c 'del(.states)')" "council"
send '[{"id":"m2","title":"For finance only","message":"","severity":"warning","status":"active","teams":["Finance"]}]'
eventually 10 "message for a group reaches that group" "desktop PC-FIN-07" "For finance only"
refuse "other desktops do not get it" "$(desktop PC-ACME-01)" "For finance only"

# Another name for the group while the message is open: the hub still knows the old one. Its report
# must stay as it was, not turn into a refusal.
m2() { report | jq -c '[.states[]|select(.id=="m2")|[.state,.rejected]]'; }
eventually 10 "the hub learns the message is shown" m2 '^\[\["shown",null\]\]$'
inst -X PUT "$INST/api/admin/teams/$finance" -d '{"name":"Accounting","targets":["host:PC-FIN-*"]}' >/dev/null
eventually 10 "the hub gets the new name" "report | jq -c .teams" '^\["Accounting"\]$'
touch "$work/messages.json"   # new revision: the hub sends the message with the old name again
sleep 2
touch "$work/messages.json"
sleep 2
expect "a renamed group is not reported as refused" "$(m2)" '^\[\["shown",null\]\]$'
expect "the group still sees the message" "$(desktop PC-FIN-07)" "For finance only"

setting hub_messages approve
send '[{"id":"m3","title":"Needs approval","message":"","severity":"info","status":"active","teams":[]}]'
eventually 10 "approval mode holds hub messages back" "inst $INST/api/admin/incidents" "Needs approval"
refuse "held messages are not shown" "$(desktop)" "Needs approval"
touch "$work/messages.json"   # new revision: report again
eventually 10 "hub learns the message waits for approval" report '"id":"m3","state":"pending"'
expect "hub learns the approval setting" "$(report)" '"accepts":"approve"'
held=$(inst "$INST/api/admin/incidents" | jq -r '.incidents[]|select(.title=="Needs approval")|.id')
inst -X DELETE "$INST/api/admin/incidents/$held" >/dev/null
# No new revision here: the server must drop its waiting long-poll (25 s) and report at once.
eventually 10 "hub learns the message was declined right away" report '"id":"m3","state":"discarded","by":"api"'
sleep 2
expect "declined message does not come back" "$(inst "$INST/api/admin/incidents" | jq -r '[.incidents[]|select(.title=="Needs approval")|.status]|join(",")')" '^discarded$'
held_end() { inst "$INST/api/admin/incidents" | jq -r '.incidents[]|select(.title=="Needs approval")|.ends_at'; }
send '[{"id":"m3","title":"Needs approval","message":"","severity":"info","status":"resolved","teams":[]}]'
eventually 10 "provider's all-clear is noted on the declined message" held_end '^[0-9]'

# Silent alarm: reported with its id, and the provider can end it (also with hub messages switched off).
current=$(inst "$INST/api/admin/settings")
inst -X PUT "$INST/api/admin/settings" -d "$(printf '%s' "$current" | sed 's/"alarm_enabled":false/"alarm_enabled":true/')" >/dev/null
inst -X PUT "$INST/api/admin/alarm/rules" -d '{"rules":[{"name":"Secret rule","enabled":true,"sources":["host:PC-*"],"targets":["host:PC-SECRET-*"],"fallback":"off"}]}' >/dev/null
curl -fsS -H "Authorization: Bearer $IC" -H 'Content-Type: application/json' -X POST "$INST/api/client/alarm" \
  -d '{"user":"anna","computer":"PC-ACME-01"}' >/dev/null
alarm=$(inst "$INST/api/admin/incidents" | jq -r '.incidents[]|select(.source=="alarm" and .status=="active")|.id')
expect "silent alarm is raised" "$alarm" '^[0-9a-f-]\{36\}$'
touch "$work/messages.json"
eventually 10 "hub receives the alarm with its id" report "\"severity\":\"alarm\",\"source\":\"alarm\",\"id\":\"$alarm\""
expect "the alarm follows a rule here" "$(inst "$INST/api/admin/incidents")" '"rule":"Secret rule"'
refuse "the hub learns neither the rule nor its recipients" "$(report)" 'Secret rule\|PC-SECRET\|"plan"'
refuse "other messages carry no id" "$(report | jq -c '[.incidents[]|select(.source!="alarm")|.id]')" '"'
printf '["%s"]' "$alarm" > "$work/resolve.json"; touch "$work/messages.json"
alarm_by() { inst "$INST/api/admin/incidents" | jq -r ".incidents[]|select(.id==\"$alarm\")|.status+\" \"+.resolved_by"; }
eventually 10 "the provider ends the alarm" alarm_by '^resolved hub:Test hub$'
eventually 10 "the ended alarm leaves the report" "report | jq -c '[.incidents[]|select(.source==\"alarm\")]'" '^\[\]$'
rm -f "$work/resolve.json"

setting hub_messages off
send '[{"id":"m4","title":"Switched off","message":"","severity":"info","status":"active","teams":[]}]'
sleep 3
refuse "switched off: hub messages are not accepted" "$(inst "$INST/api/admin/incidents")" "Switched off"

kill %1
python3 -I "$here/fake-hub.py" --port 18080 --token other-token-0000000000000000000 --dir "$work" &
eventually 40 "rejected token is shown" "inst $INST/api/admin/uplink" "rejected the token"
echo "All connection checks passed."
