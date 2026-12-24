#!/usr/bin/env bash
# End-to-end check of Entra ID recipients against scripts/fake-entra.py (no tenant needed):
# sign-in, search, groups (also nested), checked identities, members, and the start-up errors.
#   scripts/entra-test.sh server/target/release/notiflag-server
set -euo pipefail
BIN="${1:?path to the notiflag-server binary}"
here="$(cd "$(dirname "$0")" && pwd)"
work=$(mktemp -d)
cleanup() { kill $(jobs -p) 2>/dev/null || true; rm -rf "$work"; }
trap cleanup EXIT

FAKE=http://127.0.0.1:18090
INST=http://127.0.0.1:18091
IA=entra-admin-token-0123456789abcdef012345
IC=entra-client-token-0123456789abcdef01234
TENANT=11111111-2222-3333-4444-555555555555
APP=aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee
ANNA=00000000-0000-0000-0000-00000000000a
BOB=00000000-0000-0000-0000-00000000000b
INNER=00000000-0000-0000-0000-000000000001
OUTER=00000000-0000-0000-0000-000000000002
EMPTY=00000000-0000-0000-0000-000000000003
FRESH=00000000-0000-0000-0000-000000000004

up() { for _ in $(seq 1 30); do curl -fsS "$1" >/dev/null 2>&1 && return 0; sleep 1; done; echo "FAIL $1 did not start"; exit 1; }
inst() { curl -fsS -H "Authorization: Bearer $IA" -H 'Content-Type: application/json' "$@"; }
# Answer text and status, also for refused calls.
try() { curl -sS -w ' [%{http_code}]' -H "Authorization: Bearer $IA" -H 'Content-Type: application/json' "$@"; }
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
send() { inst -X POST "$INST/api/admin/incidents" -d "{\"title\":\"$1\",\"targets\":[\"$2\"]}" >/dev/null; }

# ---- keys: one for the server's sign-in, one as the tenant's signing key ----
b64url() { openssl base64 -A | tr '+/' '-_' | tr -d '='; }
key() { openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:2048 -out "$1" 2>/dev/null; }
key "$work/server.key"
openssl req -new -x509 -key "$work/server.key" -days 2 -subj /CN=test -out "$work/server.crt" 2>/dev/null
cat "$work/server.key" "$work/server.crt" > "$work/entra.pem"
key "$work/tenant.key"
key "$work/other.key"
n=$(openssl rsa -in "$work/tenant.key" -noout -modulus | sed 's/^Modulus=//' \
  | python3 -Ic 'import sys; sys.stdout.buffer.write(bytes.fromhex(sys.stdin.read().strip()))' | b64url)
printf '{"keys":[{"kty":"RSA","use":"sig","kid":"k1","n":"%s","e":"AQAB"}]}' "$n" > "$work/jwks.json"
cat > "$work/tenant.json" <<JSON
{"tenant":"$TENANT","client_id":"$APP",
 "users":[{"id":"$ANNA","displayName":"Anna Example","userPrincipalName":"anna@example.com"},
          {"id":"$BOB","displayName":"Bob Example","userPrincipalName":"bob@example.com"}],
 "groups":[{"id":"$INNER","displayName":"Sales","members":["$ANNA"]},
           {"id":"$OUTER","displayName":"Sales worldwide","members":["$INNER"]},
           {"id":"$EMPTY","displayName":"Nobody","members":[]},
           {"id":"$FRESH","displayName":"Starred","members":["$ANNA"]}]}
JSON
# token <oid> [signing key] [tenant]: what Windows would hand to the client.
token() {
  local t; t=$(date +%s)
  local head body
  head=$(printf '{"alg":"RS256","typ":"JWT","kid":"k1"}' | b64url)
  body=$(printf '{"aud":"%s","iss":"%s/%s/v2.0","tid":"%s","azp":"%s","scp":"notiflag.client","oid":"%s","nbf":%d,"exp":%d}' \
    "$APP" "$FAKE" "${3:-$TENANT}" "${3:-$TENANT}" "$APP" "$1" $((t - 60)) $((t + 3600)) | b64url)
  printf '%s.%s.%s' "$head" "$body" \
    "$(printf '%s.%s' "$head" "$body" | openssl dgst -sha256 -sign "$work/${2:-tenant.key}" -binary | b64url)"
}
# desktop <user> <computer> [token]
desktop() {
  curl -fsS -H "Authorization: Bearer $IC" ${3:+-H "X-Notiflag-Identity: $3"} \
    "$INST/api/client/state?user=$1&computer=$2&version=9.9.9"
}

# ---- configuration errors: one clear line and exit code 1, no panic ----
start_error() {
  local name="$1" want="$2" out code=0; shift 2
  out=$(env ADMIN_TOKEN=$IA CLIENT_TOKEN=$IC DATABASE_PATH="$work/never.sqlite" LISTEN_ADDR=127.0.0.1:18092 "$@" \
    timeout 10 "$BIN" 2>&1) || code=$?
  expect "$name" "$out [exit $code]" "$want.*\[exit 1\]"
  refuse "$name: no panic" "$out" "panicked"
}
start_error "HUB_URL without HUB_TOKEN stops the start" "HUB_TOKEN is empty" HUB_URL=https://hub.example.com
start_error "HUB_TOKEN without HUB_URL stops the start" "HUB_URL is empty" HUB_TOKEN=sbh_0123456789abcdef0123
start_error "a domain name as tenant stops the start" "must be the tenant ID" ENTRA_ENABLED=yes ENTRA_TENANT_ID=example.com
start_error "a missing key stops the start" "is the key mounted" ENTRA_ENABLED=yes ENTRA_TENANT_ID=$TENANT \
  ENTRA_CLIENT_ID=$APP ENTRA_CERT_PATH="$work/none.pem"

# ---- without Entra ID ----
start() {
  env ADMIN_TOKEN=$IA CLIENT_TOKEN=$IC DATABASE_PATH="$work/server.sqlite" LISTEN_ADDR=127.0.0.1:18091 UPDATE_CHECK=no "$@" \
    "$BIN" >>"$work/server.log" 2>&1 &
  server=$!
  up "$INST/health"
}
start ENTRA_ENABLED=no
expect "off: status says so" "$(inst "$INST/api/admin/entra")" '"enabled":false'
expect "off: Entra recipients are refused" \
  "$(try -X POST "$INST/api/admin/incidents" -d "{\"title\":\"x\",\"targets\":[\"entra-group:$INNER\"]}")" 'ENTRA_ENABLED=yes \[400\]'
refuse "off: desktops are not asked for an identity" "$(desktop anna PC-1)" '"client_id"'
kill $server; wait $server 2>/dev/null || true

# ---- with Entra ID ----
python3 -I "$here/fake-entra.py" --port 18090 --dir "$work" &
up "$FAKE/$TENANT/discovery/v2.0/keys"
start ENTRA_ENABLED=yes ENTRA_TENANT_ID=$TENANT ENTRA_CLIENT_ID=$APP ENTRA_CERT_PATH="$work/entra.pem" \
  ENTRA_LOGIN_URL=$FAKE ENTRA_GRAPH_URL=$FAKE

expect "status needs the admin" "$(curl -s -o /dev/null -w '%{http_code}' "$INST/api/admin/entra")" 401
expect "members need the admin" "$(curl -s -o /dev/null -w '%{http_code}' "$INST/api/admin/entra/members?target=entra-group:$INNER")" 401
expect "sign-in and permissions are tested" "$(inst -X POST "$INST/api/admin/entra/test")" '"ok":true'
expect "groups are found by name" "$(inst "$INST/api/admin/entra/search?kind=group&q=world")" "\"id\":\"$OUTER\""
expect "users are found by name" "$(inst "$INST/api/admin/entra/search?kind=user&q=anna")" '"detail":"anna@example.com"'
expect "one letter is not searched" "$(inst "$INST/api/admin/entra/search?kind=group&q=s")" '"results":\[\]'
expect "the web UI offers Entra recipients" "$(inst "$INST/api/admin/targets")" '"entra":{'

A=$(token "$ANNA"); B=$(token "$BOB")
expect "desktops are told the app" "$(desktop anna PC-ANNA "$A")" "\"client_id\":\"$APP\""
desktop bob PC-BOB "$B" >/dev/null

send "For Sales" "entra-group:$INNER"
eventually 15 "a group reaches its member" 'desktop anna PC-ANNA "$A"' "For Sales"
refuse "others do not get it" "$(desktop bob PC-BOB "$B")" "For Sales"
refuse "the user name alone is not enough" "$(desktop anna PC-ANNA)" "For Sales"
refuse "a token signed with another key is not accepted" "$(desktop anna PC-ANNA "$(token "$ANNA" other.key)")" "For Sales"
refuse "a token of another tenant is not accepted" \
  "$(desktop anna PC-ANNA "$(token "$ANNA" tenant.key 99999999-2222-3333-4444-555555555555)")" "For Sales"
send "For Sales worldwide" "entra-group:$OUTER"
eventually 15 "a nested group reaches its member" 'desktop anna PC-ANNA "$A"' "For Sales worldwide"
send "For nobody" "entra-group:$EMPTY"
send "For Bob" "entra-user:$BOB"
expect "a user is reached" "$(desktop bob PC-BOB "$B")" "For Bob"
refuse "other users are not" "$(desktop anna PC-ANNA "$A")" "For Bob"

# Notification groups and integrations take Entra recipients as well.
inst -X POST "$INST/api/admin/teams" -d "{\"name\":\"Field\",\"targets\":[\"entra-group:$INNER\",\"host:PC-X\"]}" >/dev/null
send "For the field" "team:Field"
expect "a notification group with an Entra group works" "$(desktop anna PC-ANNA "$A")" "For the field"
made=$(inst -X POST "$INST/api/admin/integrations" \
  -d "{\"name\":\"mon\",\"unmatched\":\"publish\",\"targets\":[\"entra-group:$INNER\"]}")
curl -fsS -X POST "$INST/api/hooks/$(printf '%s' "$made" | jq -r .token)" -H 'Content-Type: application/json' \
  -d '{"status":"DOWN","host":"crm01"}' >/dev/null
expect "an integration reaches an Entra group" "$(desktop anna PC-ANNA "$A")" "crm01"
refuse "and nobody else" "$(desktop bob PC-BOB "$B")" "crm01"

wrong() { try -X POST "$INST/api/admin/incidents" -d "{\"title\":\"x\",\"targets\":[\"$1\"]}"; }
expect "device groups are refused with a reason" "$(wrong "entra-device-group:$INNER")" 'device groups are not supported.*\[400\]'
expect "an unknown kind lists every kind" "$(wrong "nonsense:x")" 'entra-group, entra-user.*\[400\]'
expect "a name instead of an ID is refused" "$(wrong "entra-group:Sales")" '\[400\]'

eventually 15 "status shows the recipients with their members" "inst $INST/api/admin/entra" '"name":"Sales worldwide"'
refuse "without errors" "$(inst "$INST/api/admin/entra" | jq -c '[.targets[].error]')" '"'
sleep 3   # desktops are written to the database every two seconds
members=$(inst "$INST/api/admin/entra/members?target=entra-group:$OUTER")
reach() { inst -X POST "$INST/api/admin/reach" -d "{\"recipients\":[[\"entra-group:$1\"]]}" | jq -c '.reach[0]'; }
expect "a group in use is counted by the verified accounts" "$(reach "$OUTER")" '{"count":1,"unknown":\[\]}'
expect "one not in use is unknown, not nobody" "$(reach "$FRESH")" "\"unknown\":\[\"entra-group:$FRESH\"\]"
inst -X POST "$INST/api/admin/favourites" -d "{\"target\":\"entra-group:$FRESH\",\"star\":true}" >/dev/null
eventually 15 "a star has its members read" "reach $FRESH" '"count":1,"unknown":\[\]'
GONE=00000000-0000-0000-0000-0000000000ff
inst -X POST "$INST/api/admin/favourites" -d "{\"target\":\"entra-group:$GONE\",\"star\":true}" >/dev/null
eventually 15 "a group Entra ID does not know is marked" "inst $INST/api/admin/favourites | jq -c '[.favourites[].found]'" '^\[true,false\]$'
inst -X POST "$INST/api/admin/favourites" -d "{\"target\":\"entra-group:$GONE\",\"star\":false}" >/dev/null
expect "members are listed with their names" "$members" '"name":"Anna Example"'
expect "and the computer they were verified on" "$members" '"computers":\["PC-ANNA"\]'
expect "members of something else are refused" "$(try "$INST/api/admin/entra/members?target=host:PC-1")" '\[400\]'
refuse "names of members are not stored" "$(cat "$work"/server.sqlite* | tr -cd "[:print:]")" "anna@example.com"
expect "the computer list shows the verified account" \
  "$(inst "$INST/api/admin/computers" | jq -c '.computers[]|select(.computer=="pc-anna")|.entra')" true

# ---- rules of the silent alarm by Entra group ----
inst -X PUT "$INST/api/admin/settings" -d "$(inst "$INST/api/admin/settings" | jq -c '.alarm_enabled=true | .alarm_cooldown_seconds=0 | .alarm_targets=["host:PC-STANDARD"] | .alarm_fallback="off"')" >/dev/null
inst -X PUT "$INST/api/admin/alarm/rules" -d "{\"rules\":[{\"name\":\"Sales\",\"enabled\":true,\"sources\":[\"entra-group:$OUTER\"],\"targets\":[\"entra-user:$BOB\"]}]}" >/dev/null
# press <user> <computer> [token]: raises an alarm, shows the rule it got in brackets, and ends it.
# At most five alarms in ten minutes, so the rest is checked without raising one.
press() {
  curl -fsS -H "Authorization: Bearer $IC" ${3:+-H "X-Notiflag-Identity: $3"} -H 'Content-Type: application/json' \
    -X POST "$INST/api/client/alarm" -d "{\"user\":\"$1\",\"computer\":\"$2\"}" >/dev/null
  local open; open=$(inst "$INST/api/admin/incidents" | jq -c '[.incidents[]|select(.source=="alarm" and .status=="active")][0]')
  inst -X POST "$INST/api/admin/incidents/$(printf '%s' "$open" | jq -r .id)/resolve" >/dev/null
  printf '%s' "$open" | jq -r '"[" + .alarm.plan.rule + "]"'
}
sleep 3
expect "a rule by Entra group applies with the account in the request" "$(press anna PC-ANNA "$A")" '^\[Sales\]$'
expect "and for older clients by the account proved last" "$(press anna PC-ANNA)" '^\[Sales\]$'
expect "not for another user of the same computer" "$(press carl PC-ANNA)" '^\[\]$'
expect "nor for an account outside the group" "$(press bob PC-BOB "$B")" '^\[\]$'
desktop anna TS-01 "$A" >/dev/null; desktop bob TS-01 "$B" >/dev/null; sleep 3
which_rule() { inst "$INST/api/admin/alarm/rule?user=$1&computer=TS-01" | jq -c '[.plan.rule,.account_unknown]'; }
expect "on a terminal server each session has its own account" "$(which_rule anna)" '\["Sales",false\]'
expect "and not that of a colleague" "$(which_rule bob)" '\["",false\]'
expect "the check tells when there is no account" "$(which_rule carl)" '\["",true\]'

# ---- Entra ID not reachable for the app: complete error, last known members stay ----
kill $server; wait $server 2>/dev/null || true
printf 'AADSTS700027: The certificate is not registered. %s\r\nTrace ID: trace-1\r\nCorrelation ID: corr-1' \
  "$(printf 'Review the documentation. %.0s' $(seq 1 20))" > "$work/deny"
start ENTRA_ENABLED=yes ENTRA_TENANT_ID=$TENANT ENTRA_CLIENT_ID=$APP ENTRA_CERT_PATH="$work/entra.pem" \
  ENTRA_LOGIN_URL=$FAKE ENTRA_GRAPH_URL=$FAKE
failed=$(inst -X POST "$INST/api/admin/entra/test")
expect "a failed sign-in shows the code" "$failed" 'AADSTS700027'
expect "and the trace and correlation ID" "$failed" 'Trace ID: trace-1 Correlation ID: corr-1'
expect "the last known members still get messages" "$(desktop anna PC-ANNA "$A")" "For Sales worldwide"
echo "All Entra ID checks passed."
