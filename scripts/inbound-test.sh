#!/usr/bin/env bash
# End-to-end check of the inbound log of the monitoring integrations: every result appears, with
# its rule, message and decision; secrets are removed; repeats and floods are counted on one entry;
# only admins see it; with the log off nothing is kept; a broken log never stops an alert.
#   scripts/inbound-test.sh server/target/release/notiflag-server
set -euo pipefail
BIN="${1:?path to the notiflag-server binary}"
work=$(mktemp -d)
cleanup() { kill $(jobs -p) 2>/dev/null || true; rm -rf "$work"; }
trap cleanup EXIT

INST=http://127.0.0.1:18096
IA=inbound-admin-token-0123456789abcdef0123
IC=inbound-client-token-0123456789abcdef012

inst() { curl -fsS --max-time 40 -H "Authorization: Bearer $IA" -H 'Content-Type: application/json' "$@"; }
logs() { echo "--- server log"; tail -n 20 "$work/server.log"; }
expect() { if printf '%s' "$2" | grep -q -- "$3"; then echo "ok   $1"; else echo "FAIL $1"; echo "     got: $2"; logs; exit 1; fi; }
refuse() { if printf '%s' "$2" | grep -q -- "$3"; then echo "FAIL $1"; echo "     got: $2"; logs; exit 1; else echo "ok   $1"; fi; }
# integration <name> <unmatched> <delay>: prints "id token"
integration() { inst -X POST "$INST/api/admin/integrations" -d "{\"name\":\"$1\",\"unmatched\":\"$2\",\"delay_seconds\":$3}" | jq -r '"\(.integration.id) \(.token)"'; }
hook() { curl -sS --max-time 40 -X POST "$INST/api/hooks/$1" -H 'Content-Type: application/json' --data-binary "$2"; }
# newest <filter>: the entry changed last, as the list gives it
newest() { inst "$INST/api/admin/inbound?limit=1${1:-}" | jq -c '.entries[0]'; }
detail() { inst "$INST/api/admin/inbound/$1"; }
result() { newest "$@" | jq -r .result; }

ADMIN_TOKEN=$IA CLIENT_TOKEN=$IC DATABASE_PATH="$work/server.sqlite" LISTEN_ADDR=127.0.0.1:18096 UPDATE_CHECK=no \
  "$BIN" >"$work/server.log" 2>&1 &
for _ in $(seq 1 30); do curl -fsS "$INST/health" >/dev/null 2>&1 && break; sleep 1; done

read -r pub_id pub <<<"$(integration Zabbix publish 0)"
read -r held_id held <<<"$(integration Checkmk draft 0)"
read -r quiet_id quiet <<<"$(integration Kuma ignore 0)"
read -r slow_id slow <<<"$(integration Slow publish 600)"
rule=$(inst -X POST "$INST/api/admin/rules" -d '{"pattern":"mail*/*","title":"E-Mail ist gestört","targets":[]}' | jq -r '.rules[0].id')

expect "the log needs the admin" "$(curl -s -o /dev/null -w '%{http_code}' "$INST/api/admin/inbound")" 401
expect "it starts empty, kept 7 days" "$(inst "$INST/api/admin/inbound" | jq -c '[(.entries|length),.days,.max]')" '^\[0,7,5000\]$'

# ---- every result ----
hook "$pub" '{"status":"CRIT","host":"mail01","service":"SMTP","title":"SMTP down"}' >/dev/null
e=$(newest)
expect "a rule applied: published, with rule and message" "$(printf '%s' "$e" | jq -c --arg r "$rule" '[.result,.rule==$r,(.incident|length>0),.integration_name,.host,.service,.problem]')" '^\["rule",true,true,"Zabbix","mail01","SMTP",true\]$'
expect "its decision: rule 1, on host/service" "$(detail "$(printf '%s' "$e" | jq -r .id)" | jq -c '[.format,(.path|map(.step)),.path[1].position,.path[1].on]')" '^\["generic",\["problem","rule"\],1,"subject"\]$'
hook "$pub" '{"status":"CRIT","host":"mail01","service":"SMTP","title":"SMTP down"}' >/dev/null
expect "a repeat of an open alert" "$(newest | jq -c '[.result,(.incident|length>0)]')" '^\["duplicate",true\]$'
hook "$pub" '{"status":"OK","host":"mail01","service":"SMTP"}' >/dev/null
expect "all-clear with an open message" "$(newest | jq -c '[.result,.problem,(.incident|length>0)]')" '^\["resolved",false,true\]$'
hook "$pub" '{"status":"OK","host":"mail01","service":"SMTP"}' >/dev/null
expect "all-clear without one" "$(result)" '^recovery_none$'
hook "$pub" '{"status":"DOWN","host":"db9","title":"db9 down"}' >/dev/null
expect "no rule, published as received" "$(newest | jq -c '[.result,.rule,(.incident|length>0)]')" '^\["published","",true\]$'
hook "$held" '{"status":"DOWN","host":"db7","title":"db7 down"}' >/dev/null
e=$(newest)
expect "no rule, held for approval" "$(printf '%s' "$e" | jq -r .result)" '^draft$'
expect "its decision: no rule of 1, setting draft" "$(detail "$(printf '%s' "$e" | jq -r .id)" | jq -c '.path[1:]')" '^\[{"checked":1,"step":"no_rule"},{"setting":"draft","step":"unmatched"}\]$'
hook "$held" '{"status":"UP","host":"db7"}' >/dev/null
expect "recovered before approval: not shown" "$(result)" '^cancelled$'
hook "$slow" '{"status":"CRIT","host":"mail02","service":"IMAP"}' >/dev/null
expect "the waiting time is a step of the decision" "$(detail "$(newest | jq -r .id)" | jq -c '.path[-1]')" '^{"seconds":600,"step":"delay"}$'
hook "$slow" '{"status":"OK","host":"mail02","service":"IMAP"}' >/dev/null
e=$(newest)
expect "recovered within the waiting time: not shown" "$(printf '%s' "$e" | jq -r .result)" '^cancelled$'
expect "it says it was still waiting" "$(detail "$(printf '%s' "$e" | jq -r .id)" | jq -r '.path[1].status')" '^waiting$'
hook "$quiet" '{"status":"DOWN","host":"printer3","title":"Toner low"}' >/dev/null
expect "no rule, dropped: in the log at once" "$(newest '&result=dropped' | jq -c '[.result,.integration_name,.title]')" '^\["dropped","Kuma","Toner low"\]$'
hook "$pub" '{"status":"acknowledged","host":"x"}' >/dev/null
expect "nothing understood in the data" "$(newest | jq -c '[.result,.reason]')" '^\["unrecognized","no_event"\]$'
expect "unreadable data is refused" "$(hook "$pub" 'this is <not json' ; echo)" 'JSON body required'
expect "and logged" "$(newest | jq -c '[.result,.reason,.integration_name]')" '^\["rejected","unreadable","Zabbix"\]$'
bad=wrong-token-0123456789abcdef0123456789
expect "an unknown token is refused" "$(curl -s -o /dev/null -w '%{http_code}' -X POST "$INST/api/hooks/$bad" -d '{"password":"pw-1"}')" 401
e=$(newest)
expect "and logged without integration" "$(printf '%s' "$e" | jq -c '[.result,.reason,.integration]')" '^\["rejected","token",""\]$'
refuse "its data without the password" "$(detail "$(printf '%s' "$e" | jq -r .id)" | jq -r .payload)" 'pw-1'

# ---- "make a rule from it" (0.12, B2): proposals and the trial; nothing is saved ----
sug() { inst "$INST/api/admin/rules/suggest?$1"; }
id_of() { inst "$INST/api/admin/inbound?limit=500$1" | jq -r '.entries[0].id'; }
expect "proposals need the admin" "$(curl -s -o /dev/null -w '%{http_code}' "$INST/api/admin/rules/suggest?inbound=1")" 401
expect "from an entry with host, service and title: four ways" "$(sug "inbound=$(id_of '&result=rule&q=mail01')" | jq -c '[.from,.host,.service,.title,.integration_name,[.choices[]|.kind+"="+.pattern]]')" \
  '^\["inbound","mail01","SMTP","SMTP down","Zabbix",\["exact=mail01/SMTP","host=mail01/\*","service=\*/SMTP","title=SMTP down"\]\]$'
expect "from a dropped alert with a host and a title" "$(sug "inbound=$(id_of '&result=dropped')" | jq -c '[.title,.severity,[.choices[]|.kind+"="+.pattern]]')" '^\["Toner low","error",\["host=printer3/\*","title=Toner low"\]\]$'
expect "not from a refused request" "$(curl -s -o /dev/null -w '%{http_code}' -H "Authorization: Bearer $IA" "$INST/api/admin/rules/suggest?inbound=$(id_of '&result=rejected')")" 404
hook "$held" '{"status":"DOWN","host":"nas1","service":"RAID","title":"RAID degraded","severity":"warning"}' >/dev/null
draft=$(newest | jq -r .incident)
expect "from a message waiting for approval: via its log entry" "$(sug "incident=$draft" | jq -c '[.from,.severity,.choices[0].pattern]')" '^\["inbound","warning","nas1/RAID"\]$'
manual=$(inst -X POST "$INST/api/admin/incidents" -d '{"title":"Wartung","message":"heute","severity":"info","targets":[]}' | jq -r .id)
expect "not from a message written by hand" "$(curl -s -o /dev/null -w '%{http_code}' -H "Authorization: Bearer $IA" "$INST/api/admin/rules/suggest?incident=$manual")" 404
trial() { inst -X POST "$INST/api/admin/rules/trial" -d "$1" | jq -c '[.checked,.matched,.earlier,.position]'; }
problems=$(python3 -c 'import sqlite3,sys; print(sqlite3.connect(sys.argv[1]).execute("SELECT COUNT(*) FROM inbound_log WHERE problem=1").fetchone()[0])' "$work/server.sqlite")
expect "trial: the latest problem events" "$(trial '{"pattern":"printer3/*"}')" "^\[$problems,1,0,2\]$"
expect "trial: what a rule further up takes first" "$(trial '{"pattern":"*/SMTP"}')" "^\[$problems,2,2,2\]$"
expect "trial: changing rule 1 itself, nothing is above it" "$(trial "{\"pattern\":\"*/SMTP\",\"id\":\"$rule\"}")" "^\[$problems,2,0,1\]$"
expect "trial: key and title count too" "$(trial '{"pattern":"RAID degraded"}')" "^\[$problems,1,0,2\]$"
expect "trial: an empty pattern is refused" "$(curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $IA" -H 'Content-Type: application/json' "$INST/api/admin/rules/trial" -d '{"pattern":" "}')" 400
# ---- "which rule applies?" (0.12, B3): the same evaluation as the real thing, nothing kept ----
check() { inst -X POST "$INST/api/admin/rules/check" -d "$1"; }
code() { curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $IA" -H 'Content-Type: application/json' "$INST/api/admin/rules/check" -d "$1"; }
count_incidents() { inst "$INST/api/admin/incidents" | jq '.incidents|length'; }
before_checks=$(count_incidents)
expect "the check needs the admin" "$(curl -s -o /dev/null -w '%{http_code}' -X POST -H 'Content-Type: application/json' "$INST/api/admin/rules/check" -d '{}')" 401
expect "a rule applies: its place, the bar text and recipients" "$(check "{\"integration\":\"$pub_id\",\"host\":\"mail03\",\"service\":\"SMTP\",\"severity\":\"warning\"}" | jq -c '[.result,.rule.position,.incident.title,.incident.severity,.incident.targets,.incident.status]')" \
  '^\["rule",1,"E-Mail ist gestört","warning",\[\],"active"\]$'
expect "the waiting time of the integration" "$(check "{\"integration\":\"$slow_id\",\"host\":\"mail04\",\"service\":\"IMAP\"}" | jq -c '[.result,.incident.delay_seconds]')" '^\["rule",600\]$'
expect "no rule: held for approval" "$(check "{\"integration\":\"$held_id\",\"host\":\"db5\",\"title\":\"db5 down\"}" | jq -c '[.result,.incident.status,.incident.title,.rule]')" '^\["draft","draft","db5 down",null\]$'
expect "no rule: dropped, no message" "$(check "{\"integration\":\"$quiet_id\",\"host\":\"cam1\"}" | jq -c '[.result,.incident,(.path|map(.step))]')" '^\["dropped",null,\["problem","no_rule","unmatched"\]\]$'
expect "checks store nothing" "$(count_incidents)" "^$before_checks\$"
# The trial says what the real thing then does.
for c in "$quiet|$quiet_id|cam2|" "$pub|$pub_id|web7|" "$held|$held_id|db8|" "$pub|$pub_id|mail07|POP"; do
  IFS='|' read -r tok iid h svc <<<"$c"
  said=$(check "{\"integration\":\"$iid\",\"host\":\"$h\",\"service\":\"$svc\",\"title\":\"$h down\"}" | jq -r .result)
  hook "$tok" "{\"status\":\"DOWN\",\"host\":\"$h\",\"service\":\"$svc\",\"title\":\"$h down\"}" >/dev/null
  expect "trial and real alert agree for $h ($said)" "$(newest "&q=$h" | jq -r .result)" "^$said\$"
done
hook "$held" '{"status":"DOWN","host":"nas2","service":"RAID","title":"RAID degraded","message":"Platte 3 fehlt","severity":"warning"}' >/dev/null
expect "from the log: the event as received, with its integration and message" "$(check "{\"inbound\":$(newest '&q=nas2' | jq .id)}" | jq -c --arg i "$held_id" '[.event.host,.event.service,.event.message,.event.severity,.integration.id==$i,.result,.open]')" \
  '^\["nas2","RAID","Platte 3 fehlt","warning",true,"draft",true\]$'
expect "from the log, tried with another integration" "$(check "{\"inbound\":$(newest '&q=nas2' | jq .id),\"integration\":\"$quiet_id\"}" | jq -c '[.integration.name,.result,.open]')" '^\["Kuma","dropped",false\]$'
expect "not from a refused request" "$(code "{\"inbound\":$(id_of '&result=rejected')}")" 400
expect "an event needs host, service or title" "$(code "{\"integration\":\"$pub_id\",\"message\":\"nur Text\"}")" 400
expect "and an integration" "$(code '{"integration":"nope","host":"x"}')" 400

expect "proposals and trials save nothing" "$(inst "$INST/api/admin/rules" | jq '.rules|length')" '^1$'

# ---- floods and repeats: counted on one entry ----
before=$(inst "$INST/api/admin/inbound?limit=500" | jq '.entries|length')
for i in $(seq 1 40); do curl -s -o /dev/null -X POST "$INST/api/hooks/flood-$i-0123456789abcdefghijklmn" -d "{\"n\":$i}"; done
after=$(inst "$INST/api/admin/inbound?limit=500" | jq '.entries|length')
expect "40 bad requests stay one entry" "$((after - before)) $(newest | jq -r .count)" '^0 41$'
for _ in 1 2 3; do hook "$quiet" '{"status":"DOWN","host":"printer3","title":"Toner low"}' >/dev/null; done
expect "the same dropped alert again: counted" "$(newest '&result=dropped' | jq .count)" '^4$'

# ---- secrets never stored ----
hook "$pub" "{\"status\":\"DOWN\",\"host\":\"web1\",\"token\":\"t-123\",\"message\":\"see $INST/api/hooks/$pub?x=1 auth Bearer abc.def and password=geheim\"}" >/dev/null
payload=$(detail "$(newest | jq -r .id)" | jq -r .payload)
for secret in t-123 "$pub" abc.def geheim; do refuse "no $secret in the stored data" "$payload" "$secret"; done
expect "the rest is kept" "$payload" '"host": "web1"'
refuse "the hook token is in no entry at all" "$(inst "$INST/api/admin/inbound?limit=500")" "$pub"

# ---- filters ----
expect "filter by result" "$(inst "$INST/api/admin/inbound?result=dropped,draft" | jq -c '[.entries[].result]|unique')" '^\["draft","dropped"\]$'
expect "filter by integration" "$(inst "$INST/api/admin/inbound?integration=$pub_id" | jq -c '[.entries[].integration_name]|unique')" '^\["Zabbix"\]$'
expect "filter by text" "$(inst "$INST/api/admin/inbound?q=toner" | jq -c '[.entries[].host]')" '^\["printer3"\]$'
seq=$(inst "$INST/api/admin/inbound" | jq .seq)
hook "$quiet" '{"status":"DOWN","host":"scanner1"}' >/dev/null
expect "live: only what changed since" "$(inst "$INST/api/admin/inbound?since=$seq" | jq -c '[.entries[].host]')" '^\["scanner1"\]$'

# ---- not kept when off, emptied on request ----
s=$(inst "$INST/api/admin/settings")
inst -X PUT "$INST/api/admin/settings" -d "$(printf '%s' "$s" | jq -c '.inbound_log_days=0')" >/dev/null
seq=$(inst "$INST/api/admin/inbound" | jq .seq)
hook "$quiet" '{"status":"DOWN","host":"off1"}' >/dev/null
expect "with the log off, nothing is kept" "$(inst "$INST/api/admin/inbound?since=$seq" | jq '.entries|length')" '^0$'
hook "$held" '{"status":"DOWN","host":"off2","title":"Disk full"}' >/dev/null
offdraft=$(inst "$INST/api/admin/incidents" | jq -r '[.incidents[]|select(.status=="draft" and .title=="Disk full")][0].id')
expect "a waiting message without log entry: proposed from its title" "$(sug "incident=$offdraft" | jq -c '[.from,[.choices[]|.kind+"="+.pattern]]')" '^\["incident",\["title=Disk full"\]\]$'
expect "trial with the log off says so" "$(inst -X POST "$INST/api/admin/rules/trial" -d '{"pattern":"x"}' | jq -c '[.days]')" '^\[0\]$'
inst -X PUT "$INST/api/admin/settings" -d "$(printf '%s' "$s" | jq -c '.inbound_log_days=500|.inbound_log_max=5')" >/dev/null
expect "limits are kept in range" "$(inst "$INST/api/admin/settings" | jq -c '[.inbound_log_days,.inbound_log_max]')" '^\[90,100\]$'
# Something to empty: while the log was off, the housekeeping may already have emptied it.
hook "$quiet" '{"status":"DOWN","host":"keep1"}' >/dev/null
expect "the log can be emptied" "$(inst -X DELETE "$INST/api/admin/inbound" | jq '.deleted>0') $(inst "$INST/api/admin/inbound" | jq '.entries|length')" '^true 0$'

# ---- a broken log never stops an alert ----
python3 -c 'import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); c.execute("DROP TABLE inbound_log"); c.commit()' "$work/server.sqlite"
expect "the alert is still published" "$(hook "$pub" '{"status":"CRIT","host":"mail05","service":"SMTP"}')" '"events":\["created"\]'
expect "and the failure is in the server log" "$(cat "$work/server.log")" 'inbound log: '

echo "All inbound log checks passed."
