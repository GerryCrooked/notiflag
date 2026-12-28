#!/usr/bin/env bash
# End-to-end check against a running server: manual message, monitoring webhook with
# rule, delay, auto-resolve, and what a desktop client would receive.
#   BASE=http://127.0.0.1:8080 ADMIN_TOKEN=... CLIENT_TOKEN=... scripts/smoke-test.sh
set -euo pipefail
BASE="${BASE:-http://127.0.0.1:8080}"
: "${ADMIN_TOKEN:?set ADMIN_TOKEN}" "${CLIENT_TOKEN:?set CLIENT_TOKEN}"
admin() { curl -fsS -H "Authorization: Bearer $ADMIN_TOKEN" -H 'Content-Type: application/json' "$@"; }
client() { curl -fsS -H "Authorization: Bearer $CLIENT_TOKEN" "$BASE/api/client/state?user=test&computer=${1:-PC-TEST-01}&version=9.9.9"; }
field() { sed -n "s/.*\"$1\":\"\\([^\"]*\\)\".*/\\1/p" | head -n1; }
expect() { if printf '%s' "$2" | grep -q -- "$3"; then echo "ok   $1"; else echo "FAIL $1"; echo "     got: $2"; exit 1; fi; }
refuse() { if printf '%s' "$2" | grep -q -- "$3"; then echo "FAIL $1"; echo "     got: $2"; exit 1; else echo "ok   $1"; fi; }

expect "health" "$(curl -fsS "$BASE/health")" "ok"
expect "meta" "$(curl -fsS "$BASE/api/meta")" '"version"'
expect "client token required" "$(curl -s -o /dev/null -w '%{http_code}' "$BASE/api/client/state")" "401"

id=$(admin -X POST "$BASE/api/admin/incidents" -d '{"title":"Smoke test","message":"manual","severity":"info"}' | field id)
expect "manual message reaches clients" "$(client)" "Smoke test"
admin -X POST "$BASE/api/admin/incidents/$id/resolve" >/dev/null
expect "resolved is delivered as all-clear" "$(client)" '"status":"resolved"'
expect "publisher and resolver are recorded" "$(admin "$BASE/api/admin/incidents")" '"created_by":"api"'
expect "resolver is recorded" "$(admin "$BASE/api/admin/incidents")" '"resolved_by":"api"'
admin -X DELETE "$BASE/api/admin/incidents/$id" >/dev/null

# Called off before it began: nobody saw it, so nobody gets an all-clear either.
id=$(admin -X POST "$BASE/api/admin/incidents" -d "{\"title\":\"Smoke maintenance\",\"starts_at\":$(($(date +%s) + 3600))}" | field id)
refuse "a planned message is not shown yet" "$(client)" "Smoke maintenance"
admin -X POST "$BASE/api/admin/incidents/$id/resolve" >/dev/null
refuse "called off before it began, it never appears" "$(client)" "Smoke maintenance"
expect "it is in the history" "$(admin "$BASE/api/admin/incidents" | jq -r '.incidents[]|select(.title=="Smoke maintenance").status')" '^resolved$'
admin -X DELETE "$BASE/api/admin/incidents/$id" >/dev/null
# It began and its time ran out: the all-clear comes as before.
t=$(date +%s)
id=$(admin -X POST "$BASE/api/admin/incidents" -d "{\"title\":\"Smoke window\",\"starts_at\":$((t + 2)),\"ends_at\":$((t + 6))}" | field id)
sleep 4
expect "a planned message begins on time" "$(client)" '"status":"active","title":"Smoke window"'
sleep 5
expect "ended by the schedule, it is delivered as all-clear" "$(client)" '"status":"resolved","title":"Smoke window"'
admin -X DELETE "$BASE/api/admin/incidents/$id" >/dev/null

id=$(admin -X POST "$BASE/api/admin/incidents" -d '{"title":"Only accounting","targets":["host:PC-ACC-*"]}' | field id)
expect "host target matches" "$(client PC-ACC-07)" "Only accounting"
refuse "host target excludes others" "$(client PC-HR-01)" "Only accounting"
admin -X DELETE "$BASE/api/admin/incidents/$id" >/dev/null

team=$(admin -X POST "$BASE/api/admin/teams" -d '{"name":"Testers","targets":["host:PC-QA-*"]}' | field id)
id=$(admin -X POST "$BASE/api/admin/incidents" -d '{"title":"Only testers","targets":["team:Testers"]}' | field id)
expect "notification group reaches its members" "$(client PC-QA-03)" "Only testers"
refuse "notification group excludes others" "$(client PC-HR-01)" "Only testers"
expect "unknown notification group is refused" "$(curl -s -o /dev/null -w '%{http_code}' -H "Authorization: Bearer $ADMIN_TOKEN" -H 'Content-Type: application/json' -X POST "$BASE/api/admin/incidents" -d '{"title":"x","targets":["team:Nobody"]}')" "400"
admin -X DELETE "$BASE/api/admin/incidents/$id" >/dev/null
admin -X DELETE "$BASE/api/admin/teams/$team" >/dev/null

rule=$(admin -X POST "$BASE/api/admin/rules" -d '{"pattern":"smoke-mail*/*","title":"E-mail is disrupted","message":"Affected: {host}"}' | field id)
made=$(admin -X POST "$BASE/api/admin/integrations" -d '{"name":"smoke-test","unmatched":"draft","delay_seconds":0}')
token=$(printf '%s' "$made" | field token); integration=$(printf '%s' "$made" | field id)
hook() { curl -fsS -X POST "$BASE/api/hooks/$token" -H 'Content-Type: application/json' -d "$1"; }

expect "problem with rule is published" "$(hook '{"status":"CRIT","host":"smoke-mail01","service":"SMTP","output":"timeout"}')" "created"
expect "rule text reaches clients" "$(client)" "Affected: smoke-mail01"
expect "repeat is de-duplicated" "$(hook '{"status":"CRIT","host":"smoke-mail01","service":"SMTP"}')" "duplicate"
expect "recovery resolves" "$(hook '{"status":"OK","host":"smoke-mail01","service":"SMTP"}')" "resolved"
expect "monitoring is recorded as publisher" "$(admin "$BASE/api/admin/incidents")" '"created_by":"monitoring:smoke-test"'
expect "problem without rule becomes a draft" "$(hook '{"status":"DOWN","host":"smoke-db9"}')" "draft"
refuse "drafts are not shown" "$(client)" "smoke-db9"
expect "recovery cancels the draft" "$(hook '{"status":"UP","host":"smoke-db9"}')" "cancelled"
expect "alertmanager payload" "$(hook '{"alerts":[{"status":"firing","fingerprint":"smoke1","labels":{"alertname":"SmokeAlert","instance":"smoke-mail02","job":"node"}}]}')" "created"
expect "alertmanager resolve" "$(hook '{"alerts":[{"status":"resolved","fingerprint":"smoke1","labels":{"alertname":"SmokeAlert"}}]}')" "resolved"
change() { admin -X PUT "$BASE/api/admin/integrations/$integration" -d "$1"; }
change '{"unmatched":"publish","targets":["host:PC-QA-*"]}' >/dev/null
expect "changed integration keeps its token" "$(hook '{"status":"DOWN","host":"smoke-edit"}')" "created"
expect "changed recipients get the message" "$(client PC-QA-03)" "smoke-edit"
refuse "others do not get it" "$(client PC-HR-01)" "smoke-edit"
expect "renaming keeps the recipients" "$(change '{"name":"smoke-renamed"}')" '"targets":\["host:PC-QA-\*"\]'
expect "recovery still matches after renaming" "$(hook '{"status":"UP","host":"smoke-edit"}')" "resolved"
expect "invalid change is refused" "$(curl -s -o /dev/null -w '%{http_code}' -H "Authorization: Bearer $ADMIN_TOKEN" -H 'Content-Type: application/json' -X PUT "$BASE/api/admin/integrations/$integration" -d '{"name":" "}')" "400"
expect "changing an unknown integration is refused" "$(curl -s -o /dev/null -w '%{http_code}' -H "Authorization: Bearer $ADMIN_TOKEN" -H 'Content-Type: application/json' -X PUT "$BASE/api/admin/integrations/nope" -d '{}')" "404"
expect "unknown token is rejected" "$(curl -s -o /dev/null -w '%{http_code}' -X POST "$BASE/api/hooks/sb_0000000000000000000000000000" -d '{}')" "401"

# Monitoring rules (0.11): the order decides, rules can be changed and exported.
wide=$(admin -X POST "$BASE/api/admin/rules" -d '{"pattern":"smoke-*","title":"Something is disrupted","tags":["Smoke"]}' | field id)
expect "a new rule comes last" "$(admin "$BASE/api/admin/rules" | jq -c '[.rules[].pattern]')" '\["smoke-mail\*/\*","smoke-\*"\]'
expect "keywords are stored in lower case" "$(admin "$BASE/api/admin/rules" | jq -c '.rules[1].tags')" '\["smoke"\]'
admin -X POST "$BASE/api/admin/rules/move" -d "{\"id\":\"$wide\",\"to\":0}" >/dev/null
expect "moved first, the wide rule applies" "$(hook '{"status":"CRIT","host":"smoke-mail03","service":"SMTP"}'; client)" "Something is disrupted"
hook '{"status":"OK","host":"smoke-mail03","service":"SMTP"}' >/dev/null
admin -X PUT "$BASE/api/admin/rules/$wide" -d '{"pattern":"smoke-*","title":"Changed text"}' >/dev/null
expect "a changed rule applies at once" "$(hook '{"status":"CRIT","host":"smoke-web1","service":"HTTP"}'; client)" "Changed text"
hook '{"status":"OK","host":"smoke-web1","service":"HTTP"}' >/dev/null
expect "the export names its format" "$(admin "$BASE/api/admin/rules/export" | jq -r '.format')" '^notiflag-monitoring-rules$'
admin -X DELETE "$BASE/api/admin/rules/$wide" >/dev/null

# A rule for one source (0.14): it fits nothing else, not even once its source is gone.
made=$(admin -X POST "$BASE/api/admin/integrations" -d '{"name":"smoke-other","unmatched":"ignore"}')
other=$(printf %s "$made" | jq -r .integration.id); other_token=$(printf %s "$made" | jq -r .token)
active() { admin "$BASE/api/admin/incidents" | jq -c '[.incidents[]|select(.status=="active").title]'; }
to_other() { curl -fsS -X POST "$BASE/api/hooks/$other_token" -H 'Content-Type: application/json' -d "$1"; }
own=$(admin -X POST "$BASE/api/admin/rules" -d "{\"pattern\":\"smoke-src*\",\"title\":\"Own source\",\"name\":\"Smoke own\",\"source\":\"$other\"}" | field id)
expect "a rule for one source applies to it" "$(to_other '{"status":"DOWN","title":"smoke-src1"}'; client)" "Own source"
to_other '{"status":"UP","title":"smoke-src1"}' >/dev/null
expect "and to no other source" "$(hook '{"status":"DOWN","title":"smoke-src1"}'; active)" "smoke-src1"
hook '{"status":"UP","title":"smoke-src1"}' >/dev/null
admin -X PUT "$BASE/api/admin/rules/$own" -d '{"pattern":"smoke-src*","title":"Own source 2"}' >/dev/null
expect "a script that does not know the source keeps it" "$(admin "$BASE/api/admin/rules" | jq -r '.rules[-1]|.source,.name,.title' | tr '\n' ' ')" "^$other Smoke own Own source 2 \$"
expect "files name the source, in version 2" "$(admin "$BASE/api/admin/rules/export" | jq -c '[.version,.rules[-1].source]')" '^\[2,"smoke-other"\]$'
admin -X DELETE "$BASE/api/admin/integrations/$other" >/dev/null
expect "without its source it still is not for all" "$(hook '{"status":"DOWN","title":"smoke-src1"}'; active)" "smoke-src1"
hook '{"status":"UP","title":"smoke-src1"}' >/dev/null
expect "an unknown source in a file is a problem of the rule" "$(admin "$BASE/api/admin/rules/export" | jq -c '{file:.,mode:"sync"}' | admin -X POST "$BASE/api/admin/rules/import" -d @- | jq -r '.problems[].error')" 'smoke-other$'
expect "files of version 1 are read, for all sources" "$(admin -X POST "$BASE/api/admin/rules/import" -d '{"mode":"append","apply":true,"file":{"format":"notiflag-monitoring-rules","version":1,"rules":[{"pattern":"smoke-v1","title":"v1"}]}}' | jq -c '.applied'; admin "$BASE/api/admin/rules" | jq -c '.rules[-1].source')" 'null'
expect "an unknown source is refused" "$(curl -s -o /dev/null -w '%{http_code}' -H "Authorization: Bearer $ADMIN_TOKEN" -H 'Content-Type: application/json' -X POST "$BASE/api/admin/rules" -d '{"pattern":"x","title":"x","source":"nope"}')" "400"
for id in $(admin "$BASE/api/admin/rules" | jq -r '.rules[]|select(.pattern|startswith("smoke-src") or . == "smoke-v1").id'); do admin -X DELETE "$BASE/api/admin/rules/$id" >/dev/null; done

# Approving (0.14): with other words, with a rule, and refused as a whole once the alert is over.
code() { curl -s -o /dev/null -w '%{http_code}' -H "Authorization: Bearer $ADMIN_TOKEN" -H 'Content-Type: application/json' "$@"; }
made=$(admin -X POST "$BASE/api/admin/integrations" -d '{"name":"smoke-approve","unmatched":"draft","targets":["host:PC-QA-*"]}')
appr=$(printf %s "$made" | jq -r .integration.id); other_token=$(printf %s "$made" | jq -r .token)
waiting() { admin "$BASE/api/admin/incidents" | jq -r '[.incidents[]|select(.status=="draft" and .source=="'"$appr"'")][0].id'; }
to_other '{"status":"DOWN","host":"smoke-ap1","service":"HTTP"}' >/dev/null; one=$(waiting)
expect "the alert and its patterns, no rule yet" "$(admin "$BASE/api/admin/rules/suggest?incident=$one" | jq -c '[.covered,.choices[0].pattern]')" '^\[null,"smoke-ap1/HTTP"\]$'
expect "a pattern that does not fit is refused" "$(code -X POST "$BASE/api/admin/incidents/$one/publish" -d '{"title":"Nope","rule":{"pattern":"other/*"}}')" "400"
expect "and nothing was sent" "$(admin "$BASE/api/admin/incidents" | jq -r '.incidents[]|select(.id=="'"$one"'")|.status,.title' | tr '\n' ' ')" "^draft HTTP"
admin -X POST "$BASE/api/admin/incidents/$one/publish" -d '{"title":"Intranet is down","rule":{"pattern":"smoke-ap1/*"}}' >/dev/null
expect "sent with the new words, to the same people" "$(admin "$BASE/api/admin/incidents" | jq -c '.incidents[]|select(.id=="'"$one"'")|[.status,.title,.targets]')" '^\["active","Intranet is down",\["host:PC-QA-\*"\]\]$'
expect "the rule is for this source" "$(admin "$BASE/api/admin/rules" | jq -c '.rules[-1]|[.pattern,.title,.source,.targets]')" "^\[\"smoke-ap1/\*\",\"Intranet is down\",\"$appr\",\[\"host:PC-QA-\\*\"\]\]\$"
expect "approved twice is refused" "$(code -X POST "$BASE/api/admin/incidents/$one/publish")" "404"
expect "the next alert needs nobody" "$(to_other '{"status":"DOWN","host":"smoke-ap1","service":"DNS"}'; active | tr '\n' ' ')" "Intranet is down.*Intranet is down"
to_other '{"status":"UP","host":"smoke-ap1","service":"HTTP"}' >/dev/null; to_other '{"status":"UP","host":"smoke-ap1","service":"DNS"}' >/dev/null
to_other '{"status":"DOWN","host":"smoke-ap2","service":"HTTP"}' >/dev/null; two=$(waiting); before=$(admin "$BASE/api/admin/rules" | jq '.rules|length')
to_other '{"status":"UP","host":"smoke-ap2","service":"HTTP"}' >/dev/null
expect "after the all-clear nothing is sent" "$(code -X POST "$BASE/api/admin/incidents/$two/publish" -d '{"rule":{"pattern":"smoke-ap2/*"}}')" "404"
expect "and no rule is created" "$(admin "$BASE/api/admin/rules" | jq '.rules|length')" "^$before\$"
to_other '{"status":"DOWN","host":"smoke-ap3","service":"HTTP"}' >/dev/null
expect "as before, with an empty body" "$(code -X POST "$BASE/api/admin/incidents/$(waiting)/publish")" "200"
to_other '{"status":"UP","host":"smoke-ap3","service":"HTTP"}' >/dev/null

# Sources as a file (0.14): no address in it; a new address ends the old one.
file=$(admin "$BASE/api/admin/integrations/export")
expect "the file names the source" "$(printf %s "$file" | jq -Sc '.sources[]|select(.name=="smoke-approve")')" '^{"delay_seconds":0,"name":"smoke-approve","targets":\["host:PC-QA-\*"\],"unmatched":"draft"}$'
expect "and holds no address" "$(printf %s "$file" | grep -ciE 'sb_|token|hash')" '^0$'
fresh=$(admin -X POST "$BASE/api/admin/integrations/$appr/token" | jq -r .token)
expect "the old address is refused" "$(code -X POST "$BASE/api/hooks/$other_token" -d '{"status":"UP","host":"x","service":"y"}')" "401"
expect "the new one works, and the rule stays" "$(code -X POST "$BASE/api/hooks/$fresh" -d '{"status":"UP","host":"x","service":"y"}'; admin "$BASE/api/admin/rules" | jq -r '.rules[-1].source')" "$appr"
import() { printf %s "$file" | jq -c "{file:(.sources=$1),existing:\"$2\",apply:$3}" | admin -X POST "$BASE/api/admin/integrations/import" -d @-; }
expect "the preview stores nothing" "$(import '[{name:"smoke-new",targets:[]}]' skip false | jq -c '[.applied,(.new|length),(.created|length)]')" '^\[false,1,0\]$'
expect "recipients that are not named are a problem" "$(import '[{name:"smoke-new"}]' skip true | jq -c '[.applied,.problems[0].source]')" '^\[false,"smoke-new"\]$'
expect "a new source gets an address that works" "$(code -X POST "$BASE/api/hooks/$(import '[{name:"smoke-new",targets:[]}]' skip true | jq -r '.created[0].token')" -d '{"status":"UP","host":"x","service":"y"}')" "200"
expect "settings are taken over, the address stays" "$(import '[{name:"SMOKE-approve",delay_seconds:7}]' update true | jq -c '.changed[0].fields|map(.field)'; code -X POST "$BASE/api/hooks/$fresh" -d '{"status":"UP","host":"x","service":"y"}')" '^200$'
for id in $(admin "$BASE/api/admin/rules" | jq -r '.rules[]|select(.pattern|startswith("smoke-ap")).id'); do admin -X DELETE "$BASE/api/admin/rules/$id" >/dev/null; done
for id in $(admin "$BASE/api/admin/integrations" | jq -r '.integrations[]|select(.name|ascii_downcase|startswith("smoke-approve") or startswith("smoke-new")).id'); do admin -X DELETE "$BASE/api/admin/integrations/$id" >/dev/null; done

sleep 3
expect "computer list shows desktops with their client version" "$(admin "$BASE/api/admin/computers")" '"version":"9.9.9"'
expect "connected computers are offered as recipients" "$(admin "$BASE/api/admin/targets")" '"PC-TEST-01"'

# How many desks a message goes to, before and after sending; favourites (0.14).
seat() { curl -fsS -H "Authorization: Bearer $CLIENT_TOKEN" "$BASE/api/client/state?user=$1&computer=$2&version=9.9.9" >/dev/null; }
seats() { seat 'CORP\\anna' SMOKE-PC1; seat anna SMOKE-TS1; seat ben SMOKE-TS1; seat cem SMOKE-TS1; }
reach() { admin -X POST "$BASE/api/admin/reach" -d "{\"recipients\":$1}" | jq -c '[.reach[].count]'; }
seats
expect "a PC counts once, a terminal server once per user" "$(reach '[["host:SMOKE-PC1"],["host:SMOKE-TS*"],["host:SMOKE-*","host:SMOKE-PC1"],["host:NOBODY-*"]]')" '^\[1,3,4,0\]$'
all=$(reach '[[]]' | tr -d '[]')
[ "$all" -ge 4 ] && echo "ok   no recipients: everyone" || { echo "FAIL everyone: $all"; exit 1; }
arrived() { admin "$BASE/api/admin/incidents" | jq -c ".incidents[]|select(.id==\"$counted\")|.reached"; }
counted=$(admin -X POST "$BASE/api/admin/incidents" -d '{"title":"Smoke counted","targets":["host:SMOKE-*"]}' | field id)
expect "nobody has it yet" "$(arrived)" '^0$'
seats; seats; seat dora OTHER-PC
expect "a message counts every desk it arrived on once" "$(arrived)" '^4$'
curl -fsS -X POST -H "Authorization: Bearer $CLIENT_TOKEN" "$BASE/api/client/bye?user=ben&computer=SMOKE-TS1" >/dev/null
expect "who signed off is not counted any more" "$(reach '[["host:SMOKE-TS*"]]')" '^\[2\]$'
admin -X POST "$BASE/api/admin/incidents/$counted/resolve" >/dev/null
seat emil SMOKE-PC9
# Why a computer is away, terminal servers and the computers that came last (0.14).
seat gus SMOKE-GONE; bye14() { curl -fsS -X POST -H "Authorization: Bearer $CLIENT_TOKEN" "$BASE/api/client/bye?user=gus&computer=SMOKE-GONE$1" >/dev/null; admin "$BASE/api/admin/computers/smoke-gone" | jq -c '[.connected,.off_reason]'; }
expect "the goodbye says why" "$(bye14 '&reason=sleep')$(bye14 '&reason=shutdown')$(bye14 '&reason=signout')" '^\[false,"sleep"\]\[false,"shutdown"\]\[false,"signout"\]$'
expect "an older client gives no reason" "$(bye14 '')" '^\[false,""\]$'
curl -fsS -H "Authorization: Bearer $CLIENT_TOKEN" "$BASE/api/client/state?user=anna&computer=SMOKE-TS1&terminal=1" >/dev/null; seat ben SMOKE-TS1; sleep 3
expect "a terminal server is one computer with its users" "$(admin "$BASE/api/admin/computers" | jq -c '[.computers[]|select(.computer=="smoke-ts1")|[.terminal,(.users|sort)]]')" '^\[\[true,\["anna","ben","cem"\]\]\]$'
expect "each user with what they see" "$(admin "$BASE/api/admin/computers/SMOKE-TS1" | jq -c '[.users[]|has("groups") and has("shows")]')" '^\[true,true,true\]$'
expect "the groups come when asked for" "$(admin "$BASE/api/admin/computers?groups=1" | jq -c '[.computers[]|has("groups")]|all')" '^true$'
expect "new computers are named" "$(admin "$BASE/api/admin/deploy" | jq -c '[.recent[]|.first_seen>0]|unique')" '^\[true\]$'
expect "after the end the number stays" "$(arrived)" '^4$'
star() { admin -X POST "$BASE/api/admin/favourites" -d "$1" | jq -c '[.favourites[].target]'; }
starred=$(admin -X POST "$BASE/api/admin/teams" -d '{"name":"Smoke star","targets":["host:SMOKE-*"]}' | field id)
expect "a group gets a star" "$(star '{"target":"team:Smoke star","star":true}')" 'team:Smoke star'
admin -X PUT "$BASE/api/admin/teams/$starred" -d '{"name":"Smoke moon","targets":["host:SMOKE-*"]}' >/dev/null
expect "the star follows a new name" "$(admin "$BASE/api/admin/targets" | jq -c '.favourites')" '"found":true,"target":"team:Smoke moon"'
expect "a computer gets none" "$(curl -s -w '%{http_code}' -H "Authorization: Bearer $ADMIN_TOKEN" -H 'Content-Type: application/json' -X POST "$BASE/api/admin/favourites" -d '{"target":"host:PC1","star":true}')" '400$'
admin -X DELETE "$BASE/api/admin/teams/$starred" >/dev/null
refuse "a deleted group takes its star along" "$(admin "$BASE/api/admin/favourites")" 'Smoke moon'
expect "asking needs the admin token" "$(curl -s -o /dev/null -w '%{http_code}' -H "Authorization: Bearer $CLIENT_TOKEN" -H 'Content-Type: application/json' -X POST "$BASE/api/admin/reach" -d '{"recipients":[[]]}')" '401'

# A message gets another text, templates, and which recipients are gone (0.14).
code() { curl -s -o /dev/null -w '%{http_code}' -H "Authorization: Bearer $ADMIN_TOKEN" -H 'Content-Type: application/json' "$@"; }
hook '{"status":"DOWN","host":"smoke-mail09","service":"SMTP"}' >/dev/null
wrong=$(admin "$BASE/api/admin/incidents" | jq -r '[.incidents[]|select(.status=="active" and (.ext_key//""|contains("smoke-mail09")))][0].id')
expect "a message on screen gets another text" "$(admin -X PUT "$BASE/api/admin/incidents/$wrong" -d '{"title":"Smoke changed","version":0}')" '"version":1'
expect "a change based on an older state is refused" "$(code -X PUT "$BASE/api/admin/incidents/$wrong" -d '{"title":"Smoke late","version":0}')" '409'
expect "other recipients are refused" "$(code -X PUT "$BASE/api/admin/incidents/$wrong" -d '{"targets":["host:PC1"]}')" '400'
expect "a repeated alert keeps the changed text" "$(hook '{"status":"DOWN","host":"smoke-mail09","service":"SMTP"}'; client)" 'Smoke changed'
expect "desktops know it as the same message" "$(client | jq -r '.incidents[]|select(.title=="Smoke changed")|"\(.id) \(.status)"')" "^$wrong active$"
expect "monitoring still ends it" "$(hook '{"status":"UP","host":"smoke-mail09","service":"SMTP"}')" 'resolved'
expect "what is over cannot be changed" "$(code -X PUT "$BASE/api/admin/incidents/$wrong" -d '{"title":"x"}')" '404'
template=$(admin -X POST "$BASE/api/admin/templates" -d '{"name":"Smoke template","title":"Smoke"}' | jq -c '.templates[]|select(.name=="Smoke template")')
expect "a template without recipients does not mean everyone" "$template" '"recipients":"choose"'
expect "a list of nobody is refused" "$(code -X POST "$BASE/api/admin/templates" -d '{"name":"Smoke none","title":"x","recipients":"list"}')" '400'
expect "examples are added when asked" "$(admin -X POST "$BASE/api/admin/templates/examples" | jq '.templates|length')" '^[6-9]$'
admin -X DELETE "$BASE/api/admin/templates/$(printf %s "$template" | jq -r .id)" >/dev/null
expect "recipients that are gone are named" "$(admin -X POST "$BASE/api/admin/targets/check" -d '{"targets":["team:Smoke moon","host:PC1"]}')" '^{"gone":\["team:Smoke moon"\]}$'
expect "templates need the admin token" "$(curl -s -o /dev/null -w '%{http_code}' -H "Authorization: Bearer $CLIENT_TOKEN" "$BASE/api/admin/templates")" '401'

start=$(date +%s); rev=$(client | sed -n 's/.*"rev":\([0-9]*\).*/\1/p')
curl -fsS -H "Authorization: Bearer $CLIENT_TOKEN" "$BASE/api/client/state?rev=$rev&wait=3" >/dev/null
[ $(( $(date +%s) - start )) -ge 2 ] && echo "ok   long-poll waits when nothing changed" || { echo "FAIL long-poll returned immediately"; exit 1; }

admin -X DELETE "$BASE/api/admin/integrations/$integration" >/dev/null
admin -X DELETE "$BASE/api/admin/rules/$rule" >/dev/null
# Silent alarm: off by default, raised by a known desktop, hidden from the session that raised it.
alarm() { curl -s -o /dev/null -w '%{http_code}' -H "Authorization: Bearer $CLIENT_TOKEN" -H 'Content-Type: application/json' \
  -X POST "$BASE/api/client/alarm" -d "{\"user\":\"${2:-test}\",\"computer\":\"$1\"}"; }
alarm_result() { curl -fsS -H "Authorization: Bearer $CLIENT_TOKEN" -H 'Content-Type: application/json' \
  -X POST "$BASE/api/client/alarm" -d "{\"user\":\"test\",\"computer\":\"$1\"}"; }
as_user() { curl -fsS -H "Authorization: Bearer $CLIENT_TOKEN" "$BASE/api/client/state?user=$1&computer=$2"; }
saved=$(admin "$BASE/api/admin/settings")
restore() { admin -X PUT "$BASE/api/admin/settings" -d "$saved" >/dev/null || true; }
trap restore EXIT
if printf '%s' "$saved" | grep -q '"alarm_enabled":false'; then
  expect "silent alarm is refused while off" "$(alarm PC-TEST-01)" "404"
fi
on=$(printf '%s' "$saved" | sed -e 's/"alarm_enabled":false/"alarm_enabled":true/' \
  -e 's/"alarm_title":"[^"]*"/"alarm_title":"Smoke alarm from {user} at {computer}"/' \
  -e 's/"alarm_targets":\[[^]]*\]/"alarm_targets":["host:PC-TEST-*","host:PC-HR-*"]/' -e 's/"alarm_cooldown_seconds":[0-9]*/"alarm_cooldown_seconds":300/' \
  -e 's/"alarm_hotkey":"[^"]*"/"alarm_hotkey":"strg+umschalt+f12"/' \
  -e 's/"sound_alarm":"[^"]*"/"sound_alarm":"custom"/' -e 's/"sound_error":"[^"]*"/"sound_error":"SystemHand"/' \
  -e 's/"sound_info":"[^"]*"/"sound_info":"C:\\\\evil.wav"/')
expect "silent alarm settings are saved" "$(admin -X PUT "$BASE/api/admin/settings" -d "$on")" '"alarm_hotkey":"Ctrl+Shift+F12"'
bad_key=$(printf '%s' "$on" | sed 's/"alarm_hotkey":"[^"]*"/"alarm_hotkey":"Ctrl+C"/')
expect "a hotkey that would block typing is refused" "$(curl -s -o /dev/null -w '%{http_code}' -H "Authorization: Bearer $ADMIN_TOKEN" -H 'Content-Type: application/json' -X PUT "$BASE/api/admin/settings" -d "$bad_key")" "400"
expect "desktops are told the hotkey" "$(client)" '"hotkey":"Ctrl+Shift+F12"'
expect "single press unless switched on" "$(client)" '"double_press":false'
wav=$(mktemp); trap 'restore; rm -f "$wav"' EXIT
printf 'RIFF\0\0\0\0WAVEfmt ' >"$wav"; head -c 64 /dev/zero >>"$wav"
expect "a WAV sound is uploaded" "$(curl -fsS -H "Authorization: Bearer $ADMIN_TOKEN" -X PUT --data-binary "@$wav" "$BASE/api/admin/sounds/alarm")" '"hash"'
expect "other files are refused as sounds" "$(curl -s -o /dev/null -w '%{http_code}' -H "Authorization: Bearer $ADMIN_TOKEN" -X PUT --data-binary 'ID3 not a wav file at all, but long enough to be checked properly' "$BASE/api/admin/sounds/error")" "400"
state=$(client)
expect "desktops are told the Windows sound" "$state" '"error":"alias:SystemHand"'
expect "desktops are told the uploaded sound" "$state" '"alarm":"file:'
refuse "unknown sound values are dropped" "$state" 'evil'
expect "desktops can fetch the sound" "$(curl -fsS -o /dev/null -w '%{http_code} %{content_type}' -H "Authorization: Bearer $CLIENT_TOKEN" "$BASE/api/sounds/alarm")" "200 audio/wav"
expect "sounds need a token" "$(curl -s -o /dev/null -w '%{http_code}' "$BASE/api/sounds/alarm")" "401"
expect "silent alarm needs the client token" "$(curl -s -o /dev/null -w '%{http_code}' -X POST -H 'Content-Type: application/json' "$BASE/api/client/alarm" -d '{"user":"x","computer":"PC-TEST-01"}')" "401"
expect "silent alarm from an unknown computer is refused" "$(alarm PC-NEVER-SEEN-99)" "403"
expect "silent alarm is raised" "$(alarm_result PC-TEST-01)" '"result":"created"'
expect "other desktops see the alarm" "$(as_user anna PC-HR-01)" "Smoke alarm from test at PC-TEST-01"
expect "the alarm is its own kind" "$(as_user anna PC-HR-01)" '"severity":"alarm"'
refuse "the computer that raised it shows nothing" "$(as_user test PC-TEST-01)" "Smoke alarm"
refuse "nor does another session on that computer" "$(as_user bob PC-TEST-01)" "Smoke alarm"
expect "pressing again while open changes nothing" "$(alarm_result PC-TEST-01)" '"result":"open"'
list=$(admin "$BASE/api/admin/incidents")
expect "who raised it and where is recorded" "$list" '"created_by":"alarm:test@PC-TEST-01"'
id=$(printf '%s' "$list" | sed 's/},{/}\n{/g' | grep 'Smoke alarm from test at PC-TEST-01' | field id)
admin -X POST "$BASE/api/admin/incidents/$id/resolve" >/dev/null
expect "repeats within the cooldown are ignored" "$(alarm_result PC-TEST-01)" '"result":"cooldown"'
admin -X DELETE "$BASE/api/admin/incidents/$id" >/dev/null
curl -fsS -X POST -H "Authorization: Bearer $CLIENT_TOKEN" -H 'Content-Type: application/json' "$BASE/api/client/alarm" -d '{"user":"rdp","computer":"PC-TEST-01","device":"laptop-7"}' >/dev/null
expect "from a remote session the computer in front is named" "$(as_user anna PC-HR-01)" "Smoke alarm from rdp at LAPTOP-7 ("
id=$(admin "$BASE/api/admin/incidents" | sed 's/},{/}\n{/g' | grep 'Smoke alarm from rdp' | field id)
admin -X DELETE "$BASE/api/admin/incidents/$id" >/dev/null
admin -X DELETE "$BASE/api/admin/sounds/alarm" >/dev/null
restore; rm -f "$wav"; trap - EXIT
refuse "desktops drop the hotkey when the alarm is off again" "$(client)" '"alarm":{'

expect "license status is reported" "$(admin "$BASE/api/admin/license")" '"state":"'
echo "All checks passed."
