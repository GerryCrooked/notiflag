#!/usr/bin/env bash
# End-to-end check of the silent alarm: rules by who raises it, the plan an open alarm keeps,
# and terminal servers with several users on one computer.
#   scripts/alarm-test.sh server/target/release/notiflag-server
set -euo pipefail
BIN="${1:?path to the notiflag-server binary}"
work=$(mktemp -d)
cleanup() { kill $(jobs -p) 2>/dev/null || true; rm -rf "$work"; }
trap cleanup EXIT

INST=http://127.0.0.1:18095
IA=alarm-admin-token-0123456789abcdef012345
IC=alarm-client-token-0123456789abcdef01234

inst() { curl -fsS --max-time 40 -H "Authorization: Bearer $IA" -H 'Content-Type: application/json' "$@"; }
try() { curl -sS --max-time 40 -w ' [%{http_code}]' -H "Authorization: Bearer $IA" -H 'Content-Type: application/json' "$@"; }
# desktop <user> <computer>
desktop() { curl -fsS --max-time 40 -H "Authorization: Bearer $IC" "$INST/api/client/state?user=$1&computer=$2&version=0.9.175"; }
press() { curl -fsS --max-time 40 -H "Authorization: Bearer $IC" -H 'Content-Type: application/json' -X POST "$INST/api/client/alarm" -d "{\"user\":\"$1\",\"computer\":\"$2\"}"; }
logs() { echo "--- server log"; tail -n 20 "$work/server.log"; }
expect() { if printf '%s' "$2" | grep -q -- "$3"; then echo "ok   $1"; else echo "FAIL $1"; echo "     got: $2"; logs; exit 1; fi; }
refuse() { if printf '%s' "$2" | grep -q -- "$3"; then echo "FAIL $1"; echo "     got: $2"; logs; exit 1; else echo "ok   $1"; fi; }
rules() { try -X PUT "$INST/api/admin/alarm/rules" -d "{\"rules\":[$1]}"; }
which_rule() { inst "$INST/api/admin/alarm/rule?user=$1&computer=$2"; }
alarm() { inst "$INST/api/admin/incidents" | jq -c --arg by "alarm:$1" '[.incidents[]|select(.created_by==$by)][0]'; }

ADMIN_TOKEN=$IA CLIENT_TOKEN=$IC DATABASE_PATH="$work/server.sqlite" LISTEN_ADDR=127.0.0.1:18095 UPDATE_CHECK=no \
  "$BIN" >"$work/server.log" 2>&1 &
for _ in $(seq 1 30); do curl -fsS "$INST/health" >/dev/null 2>&1 && break; sleep 1; done

# Everybody online keeps polling, as real clients do.
( while :; do for d in "anna TS-01" "bob TS-01" "carl PC-FRONT-1" "dora PC-COUNCIL-1" "eve PC-BOSS-1" "fred PC-FIN-1"; do
    # shellcheck disable=SC2086
    desktop $d >/dev/null 2>&1 || true
  done; sleep 5; done ) &
sleep 4

team=$(inst -X POST "$INST/api/admin/teams" -d '{"name":"Front","targets":["host:PC-FRONT-*"]}' | jq -r .id)
base=$(inst "$INST/api/admin/settings" | jq -c '.alarm_enabled=true | .alarm_targets=["team:Front"] | .alarm_fallback="all"')
inst -X PUT "$INST/api/admin/settings" -d "$base" >/dev/null

# ---- rules: checks, order, switched off ----
bosses=$(inst -X POST "$INST/api/admin/teams" -d '{"name":"Bosses","targets":["host:PC-BOSS-*"]}' | jq -r .id)
finance='{"id":"fin","name":"Finance","enabled":true,"sources":["host:PC-FIN-*"],"targets":["host:PC-COUNCIL-*"],"title":"Help for {user}","fallback":"off","escalation":[{"minutes":1,"targets":["team:Bosses"]}]}'
pcs='{"name":"All PCs","enabled":true,"sources":["host:PC-*"],"targets":["team:Front"]}'
expect "rules need the admin" "$(curl -s -o /dev/null -w '%{http_code}' -X PUT -H 'Content-Type: application/json' "$INST/api/admin/alarm/rules" -d '{"rules":[]}')" 401
expect "the check needs the admin" "$(curl -s -o /dev/null -w '%{http_code}' "$INST/api/admin/alarm/rule?user=x")" 401
expect "a rule needs somebody who raises the alarm" "$(rules '{"name":"x","enabled":true}')" 'Choose who raises the alarm \[400\]'
expect "names are unique" "$(rules "$finance,$finance")" 'exists \[400\]'
expect "unknown groups are refused" "$(rules '{"name":"x","enabled":true,"sources":["team:Nope"]}')" 'Unknown notification group \[400\]'
expect "own steps are checked" "$(rules '{"name":"x","enabled":true,"sources":["host:*"],"escalation":[{"minutes":0,"all":true}]}')" '\[400\]'
expect "rules are saved" "$(rules "$finance,$pcs")" '"name":"All PCs".*\[200\]'
expect "the first rule that fits applies" "$(which_rule fred PC-FIN-1 | jq -r .plan.rule)" '^Finance$'
expect "the next one for others" "$(which_rule carl PC-FRONT-1 | jq -r .plan.rule)" '^All PCs$'
expect "no rule: standard settings" "$(which_rule anna TS-01 | jq -c '[.plan.rule,.plan.targets,.plan.fallback]')" '\["",\["team:Front"\],"all"\]'
expect "without a user, the last one there counts" "$(which_rule '' PC-FIN-1 | jq -r .user)" '^fred$'
rules "$pcs,$finance" >/dev/null
expect "the order decides" "$(which_rule fred PC-FIN-1 | jq -r .plan.rule)" '^All PCs$'
rules "$(printf '%s' "$pcs" | jq -c '.enabled=false'),$finance" >/dev/null
expect "switched off rules are skipped" "$(which_rule fred PC-FIN-1 | jq -r .plan.rule)" '^Finance$'
inst -X PUT "$INST/api/admin/settings" -d "$(printf '%s' "$base" | jq -c 'del(.alarm_rules)')" >/dev/null
expect "saving other settings keeps the rules" "$(inst "$INST/api/admin/alarm/rules" | jq -c '[.rules[].name]')" '\["All PCs","Finance"\]'
expect "settings no longer carry the rules" "$(inst "$INST/api/admin/settings" | jq -c 'has("alarm_rules")')" '^false$'
inst -X PUT "$INST/api/admin/settings" -d "$(printf '%s' "$base" | jq -c '.alarm_rules=[]')" >/dev/null
expect "rules sent along with the settings are ignored" "$(inst "$INST/api/admin/alarm/rules" | jq '.rules|length')" '^2$'

# ---- export and import ----
exported=$(inst "$INST/api/admin/alarm/rules/export")
expect "the export names its format" "$(printf '%s' "$exported" | jq -r .format)" '^notiflag-alarm-rules$'
import() { inst -X POST "$INST/api/admin/alarm/rules/import" -d "$1"; }
broken=$(printf '%s' "$exported" | jq -c '.rules[1].sources=["team:Nope"]')
expect "an import with a problem is refused as a whole" "$(import "{\"file\":$broken,\"apply\":true}" | jq -c '[.applied,.problems[0].index]')" '\[false,1\]'
expect "and nothing changes" "$(inst "$INST/api/admin/alarm/rules" | jq -c '[.rules[].name]')" '\["All PCs","Finance"\]'
expect "the preview stores nothing" "$(import "{\"file\":[$pcs],\"apply\":false}" | jq -c '[.applied,.after]')" '\[false,1\]'
expect "a fine file is imported with a keyword" "$(import "{\"file\":$exported,\"tag\":\"ci-import\",\"apply\":true}" | jq -c '[.applied,.after]')" '\[true,2\]'
expect "every imported rule carries it" "$(inst "$INST/api/admin/alarm/rules" | jq -c '[.rules[].tags[]]')" '\["ci-import","ci-import"\]'
expect "a file of the other kind is refused" "$(import '{"file":{"format":"notiflag-monitoring-rules","rules":[]}}' | jq -r '.problems[0].error')" 'monitoring rules. Rules for the silent alarm are expected'

# ---- import with sync: rules matched by name, updated in place, new ones at the end ----
synced() { import "{\"file\":$1,\"mode\":\"sync\",\"tag\":\"ci-sync\"${2:-}}"; }
names() { inst "$INST/api/admin/alarm/rules" | jq -c '[.rules[].name]'; }
again=$(inst "$INST/api/admin/alarm/rules/export")
finance_id=$(inst "$INST/api/admin/alarm/rules" | jq -r '.rules[]|select(.name=="Finance").id')
expect "the same file again: nothing new, nothing changed" "$(synced "$again" | jq -c '[.new,(.changed|length),.unchanged,(.missing|length)]')" '\[0,0,2,0\]'
lower=$(printf '%s' "$again" | jq -c '.rules[0].name="all pcs"')
expect "names are matched without case: a new spelling updates the rule" "$(synced "$lower" | jq -c '[.new,.changed[0].rule,[.changed[0].fields[].field]]')" '\[0,"all pcs",\["name"\]\]'
edited=$(printf '%s' "$again" | jq -c '(.rules[]|select(.name=="Finance")).title="Help for {user} now" | .rules += [(.rules[1]|.name="Store"|.id="x")]')
preview=$(synced "$edited")
expect "a changed and a new rule are told apart" "$(printf '%s' "$preview" | jq -c '[.new,(.changed|length),.unchanged,.changed[0].rule,[.changed[0].fields[].field]]')" '\[1,1,1,"Finance",\["title"\]\]'
expect "and show what changes" "$(printf '%s' "$preview" | jq -c '.changed[0].fields[0]|[.old,.new]')" '\["Help for {user}","Help for {user} now"\]'
fp=$(printf '%s' "$preview" | jq -r .base)
expect "the preview stores nothing" "$(names)" '\["All PCs","Finance"\]'
expect "applied with the preview's base" "$(synced "$edited" ",\"base\":\"$fp\",\"apply\":true" | jq -c '[.applied,.after]')" '\[true,3\]'
expect "updated rules keep their place, new ones come last" "$(names)" '\["All PCs","Finance","Store"\]'
expect "the updated rule keeps its id" "$(inst "$INST/api/admin/alarm/rules" | jq -r '.rules[]|select(.name=="Finance").id')" "^$finance_id\$"
expect "only the new rule gets the import keyword" "$(inst "$INST/api/admin/alarm/rules" | jq -c '[.rules[]|(.tags|index("ci-sync")!=null)]')" '\[false,false,true\]'
expect "the same file a second time changes nothing" "$(synced "$edited" | jq -c '[.new,(.changed|length),.unchanged]')" '\[0,0,3\]'
expect "a stale preview is refused" "$(try -X POST "$INST/api/admin/alarm/rules/import" -d "{\"file\":$edited,\"mode\":\"sync\",\"base\":\"$fp\",\"apply\":true}")" 'changed since the preview.* \[409\]'
twice=$(printf '%s' "$again" | jq -c '.rules += [.rules[1]]')
expect "a name twice in the file is not guessed" "$(synced "$twice" | jq -c '[.applied,.problems[0].error]')" 'false,"More than one rule'
expect "rules missing from the file stay" "$(synced "$again" | jq -c '[.missing,.after,.delete_missing]')" '\["Store"\],3,false'
fp=$(synced "$again" ',"delete_missing":true' | jq -r .base)
expect "or are deleted when asked" "$(synced "$again" ",\"delete_missing\":true,\"base\":\"$fp\",\"apply\":true" | jq -c '[.applied,.after]')" '\[true,2\]'
expect "and the list is as before" "$(inst "$INST/api/admin/alarm/rules" | jq -c '[.rules[]|[.name,.title]]')" '\["All PCs",null\],\["Finance","Help for {user}"\]'

# ---- undo: the list is kept before every import and deletion, and can be put back ----
AR="$INST/api/admin/alarm/rules"
restore() { inst -X POST "$AR/snapshots/$1/restore"; }
whole() { inst "$AR" | jq -c .rules; }
before=$(whole)
kept=$(inst "$AR/snapshots" | jq '.snapshots|length')
expect "a sync that changes nothing keeps no state" "$(synced "$again" ',"apply":true' | jq -c '[.applied,.snapshot]') $(inst "$AR/snapshots" | jq '.snapshots|length')" "^\[true,null\] $kept\$"
other='[{"name":"Only","enabled":false,"sources":["host:X"],"tags":["x"]}]'
undo=$(import "{\"file\":$other,\"mode\":\"replace\",\"apply\":true}" | jq -r .snapshot)
expect "replace all leaves one rule" "$(names)" '^\["Only"\]$'
expect "the state before is listed first, with trigger and count" "$(inst "$AR/snapshots" | jq -c '.snapshots[0]|[.id,.trigger,.actor,.count]')" "\[$undo,\"import\",\"api\",2\]"
redo=$(restore "$undo" | jq -r .snapshot)
expect "undo gives exactly the old list, content and order" "$(whole)" "^$(printf '%s' "$before" | sed 's/[][\.*^$]/\\&/g')\$"
expect "the list before the undo is kept too" "$(inst "$AR/snapshots" | jq -c '.snapshots[0]|[.id,.trigger,.count]')" "\[$redo,\"restore\",1\]"
expect "so the undo can be undone" "$(restore "$redo" | jq -c '[.restored,[.rules[].name]]')" '\[true,\["Only"\]\]'
restore "$undo" >/dev/null
fin=$(inst "$AR" | jq -r '.rules[]|select(.name=="Finance").id')
one=$(inst -X DELETE "$AR/$fin" | jq -r .snapshot)
expect "deleting one rule keeps the state before" "$(names)" '^\["All PCs"\]$'
expect "and its undo brings it back in its place" "$(restore "$one" >/dev/null; names)" '^\["All PCs","Finance"\]$'
shown=$(inst -X POST "$AR/delete" -d "{\"ids\":[\"$fin\"]}" | jq -c '[.deleted,.snapshot!=null]')
expect "deleting all shown keeps the state before" "$shown" '\[1,true\]'
expect "with its own trigger" "$(inst "$AR/snapshots" | jq -r '.snapshots[0].trigger')" '^delete_shown$'
restore "$(inst "$AR/snapshots" | jq -r '.snapshots[0].id')" >/dev/null
# A state that names a group deleted since: a clear answer, nothing changes.
gone=$(inst -X POST "$INST/api/admin/teams" -d '{"name":"Night shift","targets":["host:PC-NIGHT-*"]}' | jq -r .id)
inst -X POST "$AR" -d '{"name":"Night","enabled":true,"sources":["team:Night shift"]}' >/dev/null
night=$(inst "$AR" | jq -r '.rules[]|select(.name=="Night").id')
withgroup=$(inst -X DELETE "$AR/$night" | jq -r .snapshot)
inst -X DELETE "$INST/api/admin/teams/$gone" >/dev/null
now=$(whole)
expect "a deleted group is named instead of an error" "$(restore "$withgroup" | jq -c '[.restored,.missing_teams,.problems[0].rule]')" '\[false,\["Night shift"\],"Night"\]'
expect "and the list stays as it is" "$(whole)" "^$(printf '%s' "$now" | sed 's/[][\.*^$]/\\&/g')\$"
expect "a state of the other list is not found" "$(try -X POST "$INST/api/admin/rules/snapshots/$withgroup/restore")" '\[404\]'
expect "states need the admin" "$(curl -s -o /dev/null -w '%{http_code}' "$AR/snapshots")" 401

# ---- undo only while the list is as it was after the change (click test of rc.2) ----
gone=$(inst -X DELETE "$AR/$(inst "$AR" | jq -r '.rules[0].id')")
inst -X POST "$AR" -d '{"name":"Added later","enabled":true,"sources":["host:PC-LATER"]}' >/dev/null
expect "an undo after a later change is refused" "$(try -X POST "$AR/snapshots/$(printf '%s' "$gone" | jq -r .snapshot)/restore" -d "{\"base\":\"$(printf '%s' "$gone" | jq -r .base)\"}")" 'changed since.* \[409\]'
expect "and the later rule stays" "$(names)" '"Added later"'
latest=$(inst "$AR" | jq -r .base)
later=$(inst -X DELETE "$AR/$(inst "$AR" | jq -r '.rules[]|select(.name=="Added later").id')")
expect "right after the change it works" "$(restore_with() { inst -X POST "$AR/snapshots/$1/restore" -d "{\"base\":\"$2\"}"; }; restore_with "$(printf '%s' "$later" | jq -r .snapshot)" "$(printf '%s' "$later" | jq -r .base)" | jq -c '[.restored,([.rules[].name]|index("Added later")!=null)]')" '^\[true,true\]$'
expect "the list's fingerprint comes with it" "$latest" '^[0-9a-f]\{16\}$'
# A name twice in the file counts once in the total after the import.
dup=$(import '{"file":[{"name":"Dup","enabled":true,"sources":["host:A"]},{"name":"dup","enabled":true,"sources":["host:B"]}],"mode":"sync"}' | jq -c '[.after-.before,(.problems|length)]')
expect "a name twice in the file counts once" "$dup" '^\[1,2\]$'
# Another day: the keyword of the day before stays, so the same file changes nothing.
day1='[{"name":"Daily","enabled":true,"sources":["host:PC-DAY"]}]'
import "{\"file\":$day1,\"mode\":\"sync\",\"tag\":\"import-2026-12-16\",\"apply\":true}" >/dev/null
day2=$(inst "$AR/export" | jq -c '.rules')
expect "a day later the exported file is unchanged" "$(import "{\"file\":$day2,\"mode\":\"sync\",\"tag\":\"import-2026-12-17\"}" | jq -c '[.new,(.changed|length)]')" '^\[0,0\]$'
expect "and the file as written then as well" "$(import "{\"file\":$day1,\"mode\":\"sync\",\"tag\":\"import-2026-12-17\"}" | jq -c '[.new,(.changed|length)]')" '^\[0,0\]$'
expect "the desktops get a word for the all-clear" "$(desktop carl PC-FRONT-1 | jq -r .display.labels.all_clear)" '^All-clear$'

# ---- rules that never apply: warned about, never blocked ----
saved=$(inst "$AR" | jq -c .rules)
rules '{"name":"Front desk","enabled":true,"sources":["team:Front"]},{"name":"Front 1","enabled":true,"sources":["host:pc-front-1"]},{"name":"Other","enabled":true,"sources":["host:PC-OTHER"]}' >/dev/null
expect "a rule behind a wider one is named, with the one before it" "$(inst "$AR" | jq -c '[.never[]|[.position,.rule,.by_position,.by_rule]]')" '^\[\[2,"Front 1",1,"Front desk"\]\]$'
expect "it still applies nowhere else: the wider one wins" "$(which_rule carl PC-FRONT-1 | jq -r .plan.rule)" '^Front desk$'
expect "saving such a rule works and says so" "$(inst -X POST "$AR" -d '{"name":"Front 2","enabled":true,"sources":["host:PC-FRONT-2"]}' | jq -c '[.name,[.never[].rule]]')" '^\["Front 2",\["Front 1","Front 2"\]\]$'
first=$(inst "$AR" | jq -r '.rules[0].id')
expect "switched off, the wider one no longer hides them" "$(inst -X PUT "$AR/$first" -d '{"name":"Front desk","enabled":false,"sources":["team:Front"]}' | jq -c '.never')" '^\[\]$'
expect "a user is not taken for a computer pattern" "$(rules '{"name":"G","enabled":true,"sources":["host:PC-*"]},{"name":"U","enabled":true,"sources":["host:PC-1","user:anna"]}' >/dev/null; inst "$AR" | jq -c '.never')" '^\[\]$'
pre=$(import '{"file":[{"name":"All","enabled":true,"sources":["host:*"]},{"name":"Late","enabled":true,"sources":["host:PC-9"]}],"mode":"replace"}' | jq -c '[.applied,(.problems|length),[.never[]|[.position,.by_rule]]]')
expect "the import preview warns as well, and blocks nothing" "$pre" '^\[false,0,\[\[2,"All"\]\]\]$'
MR="$INST/api/admin/rules"
inst -X PUT "$MR" -d '{"rules":[{"pattern":"mail*","title":"Mail"},{"pattern":"MAIL01/*","title":"Mail 1"},{"pattern":"vpn*","title":"VPN"}]}' >/dev/null
expect "monitoring: a pattern inside an earlier one is named" "$(inst "$MR" | jq -c '[.never[]|[.rule,.by_rule]]')" '^\[\["MAIL01/\*","mail\*"\]\]$'
inst -X PUT "$MR" -d '{"rules":[]}' >/dev/null
rules "$(printf '%s' "$saved" | jq -c '.[]' | paste -sd, -)" >/dev/null

# ---- an alarm under a rule, and the rule deleted while it is open ----
expect "test alarms use the rules" "$(inst -X POST "$INST/api/admin/alarm/test/raise" -d '{"computer":"PC-FIN-1"}' >/dev/null; alarm api@PC-FIN-1)" '"rule":"Finance"'
expect "and say whose rule was used" "$(alarm api@PC-FIN-1 | jq -r .alarm.test_as)" '^fred$'
expect "the hotkey raises an alarm" "$(press fred PC-FIN-1)" '"created"'
raised=$(date +%s)
expect "with the rule's own title" "$(alarm fred@PC-FIN-1)" '"title":"Help for fred"'
expect "the rule's recipients see it" "$(desktop dora PC-COUNCIL-1)" "Help for fred"
refuse "the standard recipients do not" "$(desktop carl PC-FRONT-1)" "Help for fred"
refuse "nor does the computer that raised it" "$(desktop fred PC-FIN-1)" "Help for fred"
rules '' >/dev/null
expect "without rules the standard applies" "$(which_rule fred PC-FIN-1 | jq -c '[.plan.rule,.plan.fallback]')" '\["","all"\]'
expect "the open alarm keeps its rule" "$(alarm fred@PC-FIN-1 | jq -c '[.alarm.plan.rule,.targets]')" '\["Finance",\["host:PC-COUNCIL-\*"\]\]'

# ---- terminal server: two users on one computer ----
expect "an alarm from the terminal server" "$(press anna TS-01)" '"created"'
expect "goes to the standard recipients" "$(desktop carl PC-FRONT-1)" "anna at TS-01"
inst -X PUT "$INST/api/admin/settings" -d "$(printf '%s' "$base" | jq -c '.alarm_targets=["host:TS-*"]')" >/dev/null
expect "a colleague raises one for that server" "$(press bob TS-01)" '"created"'
expect "the other user there sees it" "$(desktop anna TS-01)" "bob at TS-01"
refuse "who raised it does not" "$(desktop bob TS-01)" "bob at TS-01"
refuse "not on their own PC either" "$(desktop bob PC-HOME-7)" "bob at TS-01"
sleep 3
expect "a recipient is online there, so no fallback" "$(alarm bob@TS-01 | jq -c '[.targets,.alarm.fallback,.alarm.unseen]')" '\[\["host:TS-\*"\],false,false\]'
expect "the license counts one computer" "$(inst "$INST/api/admin/computers" | jq '[.computers[]|select(.computer=="ts-01")]|length')" '^1$'

# ---- signing out ends one session, not the whole terminal server ----
bye() { curl -sS --max-time 40 -o /dev/null -w '%{http_code}' -H "Authorization: Bearer $IC" -X POST "$INST/api/client/bye?user=$1&computer=$2"; }
active() { inst "$INST/api/admin/overdue" | jq .active; }
off() { inst "$INST/api/admin/computers" | jq -r --arg c "$1" '.computers[]|select(.computer==$c)|if .signed_off_at >= .last_seen then "off" else "on" end'; }
desktop kim TS-02 >/dev/null; desktop lee TS-02 >/dev/null; desktop mia PC-SOLO >/dev/null
sleep 3
before=$(active)
expect "one of two users signs out" "$(bye 'CORP%5CKim' TS-02)" '^200$'
expect "the terminal server stays active" "$(active) $(off ts-02)" "^$before on\$"
bye lee TS-02 >/dev/null
expect "after the last one it is signed off" "$(active) $(off ts-02)" "^$((before - 1)) off\$"
bye mia PC-SOLO >/dev/null
expect "a PC with one user is signed off at once" "$(active) $(off pc-solo)" "^$((before - 2)) off\$"
# A contact not written to the database yet must not bring the session back; one of a colleague counts.
desktop kim TS-03 >/dev/null; bye kim TS-03 >/dev/null
sleep 3
expect "a goodbye right after a contact holds" "$(off ts-03)" '^off$'
desktop kim TS-03 >/dev/null; desktop lee TS-03 >/dev/null; bye kim TS-03 >/dev/null
expect "a colleague who just arrived counts as there" "$(off ts-03)" '^on$'
expect "without a user or a computer nothing breaks" "$(bye '' TS-03) $(bye lee '') $(bye '' '')" '^200 200 200$'
expect "and nobody else's session ends" "$(off ts-03)" '^on$'
# The only recipient signed out: the alarm knows at once that nobody is there.
inst -X PUT "$INST/api/admin/settings" -d "$(printf '%s' "$base" | jq -c '.alarm_targets=["host:PC-DUTY"] | .alarm_fallback="all"')" >/dev/null
desktop nia PC-DUTY >/dev/null; desktop ole PC-CALL >/dev/null; sleep 3
bye nia PC-DUTY >/dev/null
press ole PC-CALL >/dev/null
expect "the only recipient signed out: sent on right away" "$(alarm ole@PC-CALL | jq -c '[.targets,.alarm.fallback]')" '^\[\[\],true\]$'

# ---- notification groups in use ----
inst -X PUT "$INST/api/admin/settings" -d "$base" >/dev/null
expect "a group the alarm uses cannot be deleted" "$(try -X DELETE "$INST/api/admin/teams/$team")" 'settings of the silent alarm \[409\]'
inst -X PUT "$INST/api/admin/settings" -d "$(printf '%s' "$base" | jq -c '.alarm_targets=[]')" >/dev/null
rules "$pcs" >/dev/null
expect "nor one in a rule, which is named" "$(try -X DELETE "$INST/api/admin/teams/$team")" 'All PCs \[409\]'
inst -X PUT "$INST/api/admin/teams/$team" -d '{"name":"Reception","targets":["host:PC-FRONT-*"]}' >/dev/null
expect "rules follow a new name" "$(inst "$INST/api/admin/alarm/rules" | jq -c '.rules[0].targets')" '\["team:Reception"\]'
rules '' >/dev/null
expect "nor one an open alarm went to" "$(try -X DELETE "$INST/api/admin/teams/$team")" 'message that is still open: .* at TS-01 \[409\]'
for who in anna@TS-01 bob@TS-01; do inst -X POST "$INST/api/admin/incidents/$(alarm $who | jq -r .id)/resolve" >/dev/null; done
expect "an unused group can be deleted" "$(try -X DELETE "$INST/api/admin/teams/$team")" '\[200\]'

# ---- the open alarm keeps its recipients when their group gets another name ----
expect "a group only an open alarm may still escalate to cannot be deleted" "$(try -X DELETE "$INST/api/admin/teams/$bosses")" 'message that is still open: Help for fred \[409\]'
inst -X PUT "$INST/api/admin/teams/$bosses" -d '{"name":"Management","targets":["host:PC-BOSS-*"]}' >/dev/null
expect "the plan of the open alarm follows the new name" "$(alarm fred@PC-FIN-1 | jq -c '.alarm.plan.escalation[0].targets')" '^\["team:Management"\]$'

# ---- escalation of the deleted rule ----
while [ $(($(date +%s) - raised)) -lt 66 ]; do sleep 1; done
expect "the open alarm escalates as its rule said" "$(desktop eve PC-BOSS-1)" "Help for fred"
expect "and only there" "$(alarm fred@PC-FIN-1 | jq -c .targets)" '^\["host:PC-COUNCIL-\*","team:Management"\]$'
# ---- folders: the list is the tree, moves, several rules at once, sync keeps folders ----
names() { inst "$INST/api/admin/alarm/rules" | jq -c '[.rules[]|(.folder // "")+":"+.name]'; }
top='{"name":"Top","enabled":true,"sources":["host:PC-NONE"]}'
fin='{"name":"Fin","enabled":true,"sources":["host:PC-FIN-*"],"targets":["host:PC-COUNCIL-*"]}'
inf='{"name":"In F","enabled":true,"sources":["host:PC-FIN-*"],"targets":["host:PC-BOSS-*"],"folder":" F / Sub "}'
also='{"name":"Also F","enabled":true,"sources":["host:PC-X"],"folder":"f"}'
expect "a folder's rules stand together, spelled the first way" "$(rules "$inf,$top,$fin,$also" >/dev/null; names)" '^\["F/Sub:In F","F:Also F",":Top",":Fin"\]$'
expect "too deep is refused" "$(rules '{"name":"x","enabled":true,"sources":["host:A"],"folder":"1/2/3/4"}')" 'Folders can be nested 3 levels deep at most \[400\]'
rules "$top,$fin,$inf" >/dev/null
expect "the order of the tree is the order tried" "$(which_rule fred PC-FIN-1 | jq -r .plan.rule)" '^Fin$'
arr() { try -X POST "$INST/api/admin/alarm/rules/arrange" -d "$1"; }
fin_id=$(inst "$INST/api/admin/alarm/rules" | jq -r '.rules[]|select(.name=="Fin").id')
preview=$(inst -X POST "$INST/api/admin/alarm/rules/arrange" -d "{\"folder\":\"f\",\"before\":\"$fin_id\"}")
expect "a move is previewed: which rules would then never apply" "$(printf '%s' "$preview" | jq -c '[.applied,[.new_never[].rule]]')" '\[false,\["Fin"\]\]'
expect "and nothing moved" "$(names)" '^\[":Top",":Fin","F/Sub:In F"\]$'
expect "a stale move is refused" "$(arr "{\"folder\":\"F\",\"before\":\"$fin_id\",\"apply\":true,\"base\":\"0\"}")" '\[409\]'
base_fp=$(printf '%s' "$preview" | jq -r .base)
arr "{\"folder\":\"F\",\"before\":\"$fin_id\",\"apply\":true,\"base\":\"$base_fp\"}" >/dev/null
expect "moved: the folder with its sub-folder" "$(names)" '^\[":Top","F/Sub:In F",":Fin"\]$'
expect "and the alarm follows the new order" "$(which_rule fred PC-FIN-1 | jq -r .plan.rule)" '^In F$'
expect "a folder into itself is refused" "$(arr '{"folder":"F","into":"F/Sub"}')" 'into itself .*\[400\]'
in_id=$(inst "$INST/api/admin/alarm/rules" | jq -r '.rules[]|select(.name=="In F").id')
bulk() { inst -X POST "$INST/api/admin/alarm/rules/bulk" -d "$1"; }
expect "a folder switched off" "$(bulk "{\"ids\":[\"$in_id\"],\"action\":\"off\"}" | jq -c '[.changed,(.snapshot!=null)]')" '\[1,true\]'
expect "its rules are off, nothing else" "$(which_rule fred PC-FIN-1 | jq -r .plan.rule)" '^Fin$'
expect "a keyword for several rules" "$(bulk "{\"ids\":[\"$in_id\",\"$fin_id\"],\"action\":\"tag\",\"tag\":\"Standort-Nord\"}" | jq -c '[.rules[].tags[]]')" '"standort-nord".*"standort-nord"'
expect "an unknown action is refused" "$(try -X POST "$INST/api/admin/alarm/rules/bulk" -d '{"ids":[],"action":"melt"}')" '\[400\]'
expect "a folder exported alone, with its folder" "$(inst -X POST "$INST/api/admin/alarm/rules/export" -d "{\"ids\":[\"$in_id\"]}" | jq -c '[.rules[]|[.name,.folder]]')" '^\[\["In F","F/Sub"\]\]$'
file=$(inst "$INST/api/admin/alarm/rules/export" | jq -c '(.rules[]|select(.name=="In F")) |= (del(.folder)|.title="New title") | (.rules[]|select(.name=="Fin")).folder="G"')
inst -X POST "$INST/api/admin/alarm/rules/import" -d "{\"file\":$file,\"mode\":\"sync\",\"apply\":true}" >/dev/null
expect "a sync keeps the folder the file leaves out, and moves where it names one" "$(names)" '^\[":Top","F/Sub:In F","G:Fin"\]$'
monitoring() { inst -X PUT "$INST/api/admin/rules" -d "{\"rules\":[$1]}" | jq -c "$2"; }
expect "monitoring rules are on unless switched off" \
  "$(monitoring '{"pattern":"a*","title":"t"},{"pattern":"b*","title":"t","enabled":false,"folder":"Srv"}' '[.rules[]|[.enabled,(.folder // "")]]')" \
  '^\[\[true,""\],\[false,"Srv"\]\]$'
inst -X PUT "$INST/api/admin/rules" -d '{"rules":[]}' >/dev/null
rules '' >/dev/null

# ---- AI template: prompt, schema and an example that imports without problems ----
for name in EDV Bauamt IT "Building office"; do
  inst -X POST "$INST/api/admin/teams" -d "$(jq -cn --arg n "$name" '{name:$n,targets:["host:PC-BOSS-*"]}')" >/dev/null
done
expect "the AI template needs the admin" "$(curl -s -o /dev/null -w '%{http_code}' "$INST/api/admin/alarm/rules/ai-template")" 401
for kind in alarm monitoring; do
  if [ "$kind" = alarm ]; then at="$INST/api/admin/alarm/rules"; v=1; else at="$INST/api/admin/rules"; v=2; fi
  for lang in de en; do
    dir="$work/ai-$kind-$lang"; mkdir -p "$dir"
    inst -D "$dir/headers" -o "$dir/template.zip" "$at/ai-template?lang=$lang"
    python3 -m zipfile -e "$dir/template.zip" "$dir/files"
    if [ "$lang" = de ]; then example=beispiel.json; readme=LIESMICH.md; zip=ki-vorlage; else example=example.json; readme=README.md; zip=ai-template; fi
    expect "$kind/$lang: a ZIP to download" "$(cat "$dir/headers")" "notiflag-$kind-rules-$zip.zip"
    expect "$kind/$lang: prompt, schema, example, read-me" "$(cd "$dir/files" && ls | LC_ALL=C sort | tr '\n' ' ')" \
      "^$readme $example notiflag-$kind-rules.v$v.schema.json prompt.md \$"
    cmp -s <(jq -S . "$dir/files/notiflag-$kind-rules.v$v.schema.json") <(jq -S . "docs/schemas/notiflag-$kind-rules.v$v.schema.json") \
      && echo "ok   $kind/$lang: the schema is the published one" \
      || { echo "FAIL $kind/$lang: schema differs from docs/schemas"; exit 1; }
    expect "$kind/$lang: the prompt names this server's groups" "$(cat "$dir/files/prompt.md")" '`team:Building office`'
    refuse "$kind/$lang: and nothing left to fill in" "$(cat "$dir/files/prompt.md")" '{server}\|{max_'
    expect "$kind/$lang: the read-me says what not to pass on" "$(cat "$dir/files/$readme")" 'Datenschutz\|Data protection'
    expect "$kind/$lang: the example imports without problems" \
      "$(inst -X POST "$at/import" -d "{\"file\":$(cat "$dir/files/$example"),\"apply\":true}" | jq -c '[.applied,(.problems|length),.after]')" \
      '^\[true,0,4\]$'
  done
done

echo "All silent alarm checks passed."
