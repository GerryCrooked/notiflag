#!/usr/bin/env bash
# End-to-end check of backups: a download is always encrypted and needs a long enough password;
# a restore is checked first (password, format, size), shows what the backup holds, saves the
# state before and replaces all data without a restart; the state before can be restored in turn;
# automatic backups appear in the folder; only admins get anywhere.
#   scripts/backup-test.sh server/target/release/notiflag-server
set -euo pipefail
BIN="${1:?path to the notiflag-server binary}"
work=$(mktemp -d)
cleanup() { kill $(jobs -p) 2>/dev/null || true; rm -rf "$work"; }
trap cleanup EXIT

S=http://127.0.0.1:18097
A=backup-admin-token-0123456789abcdef01234
C=backup-client-token-0123456789abcdef0123
PW='richtig langes Passwort'

api() { curl -fsS --max-time 60 -H "Authorization: Bearer $A" -H 'Content-Type: application/json' "$@"; }
# code <curl args>: HTTP status and body, for refusals
code() { curl -sS --max-time 60 -o "$work/body" -w '%{http_code}' -H "Authorization: Bearer $A" "$@"; echo " $(cat "$work/body")"; }
logs() { echo "--- server log"; tail -n 25 "$work/server.log"; }
expect() { if printf '%s' "$2" | grep -q -- "$3"; then echo "ok   $1"; else echo "FAIL $1"; echo "     got: $2"; logs; exit 1; fi; }
b64() { printf '%s' "$1" | base64 | tr -d '\n'; }
rename() { api "$S/api/admin/settings" | jq --arg n "$1" '.name=$n' | api -X PUT "$S/api/admin/settings" -d @- >/dev/null; }
name() { api "$S/api/meta" | jq -r .name; }
download() { curl -fsS --max-time 60 -H "Authorization: Bearer $A" -H 'Content-Type: application/json' -X POST "$S/api/admin/backup/download" -d "$1" -o "$2"; }
check_file() { curl -sS --max-time 60 -H "Authorization: Bearer $A" -H "X-Backup-Password: $(b64 "$2")" --data-binary "@$1" "$S/api/admin/backup/check"; }

# The folder first: a server that finds no folder for its database stops at once.
mkdir -p "$work/data"
ADMIN_TOKEN=$A CLIENT_TOKEN=$C DATABASE_PATH="$work/data/notiflag.sqlite" LISTEN_ADDR=127.0.0.1:18097 UPDATE_CHECK=no \
  BACKUP_MAX_MB=1 "$BIN" >"$work/server.log" 2>&1 &
up=
for _ in $(seq 1 30); do curl -fsS "$S/health" >/dev/null 2>&1 && { up=1; break; }; sleep 1; done
[ -n "$up" ] || { echo "FAIL the server did not start"; logs; exit 1; }

# ---- data to back up ----
rename "Vorher"
read -r _ hook <<<"$(api -X POST "$S/api/admin/integrations" -d '{"name":"Zabbix","unmatched":"publish","delay_seconds":0}' | jq -r '"\(.integration.id) \(.token)"')"
api -X POST "$S/api/admin/rules" -d '{"pattern":"mail*/*","title":"E-Mail ist gestört","targets":[]}' >/dev/null
api -X POST "$S/api/admin/incidents" -d '{"title":"Wartung","message":"Heute Abend","severity":"info","targets":[]}' >/dev/null

expect "only admins" "$(curl -s -o /dev/null -w '%{http_code}' "$S/api/admin/backups")" '^401$'
expect "only admins may download" "$(curl -s -o /dev/null -w '%{http_code}' -X POST -H 'Content-Type: application/json' -d "{\"password\":\"$PW\"}" "$S/api/admin/backup/download")" '^401$'
expect "the folder starts empty, keeping 7" "$(api "$S/api/admin/backups" | jq -c '[(.files|length),.keep,.min_password,.max_mb]')" '^\[0,7,10,1\]$'

# ---- download ----
expect "no download without a password" "$(code -X POST -H 'Content-Type: application/json' -d '{}' "$S/api/admin/backup/download")" '^400 The password needs at least 10 characters$'
expect "nor with a short one" "$(code -X POST -H 'Content-Type: application/json' -d '{"password":"123456789"}' "$S/api/admin/backup/download")" '^400 '
download "{\"password\":\"$PW\"}" "$work/one.nfbackup"
expect "the download is encrypted" "$(head -c 15 "$work/one.nfbackup")" '^NOTIFLAG BACKUP$'
if grep -aq "E-Mail ist gestört\|Vorher\|SQLite format" "$work/one.nfbackup"; then echo "FAIL plain text in the download"; exit 1; else echo "ok   nothing readable in it"; fi
expect "the download is logged, without the password" "$(grep -c 'backup downloaded by api' "$work/server.log")" '^1$'
if grep -q "$PW" "$work/server.log"; then echo "FAIL password in the log"; exit 1; fi

# ---- change everything, then check the backup ----
rename "Nachher"
api -X DELETE "$S/api/admin/rules/$(api "$S/api/admin/rules" | jq -r '.rules[0].id')" >/dev/null
api -X POST "$S/api/admin/incidents" -d '{"title":"Neu","message":"danach","severity":"warning","targets":[]}' >/dev/null
expect "encrypted needs the password" "$(curl -sS -H "Authorization: Bearer $A" --data-binary "@$work/one.nfbackup" -w ' %{http_code}' "$S/api/admin/backup/check")" 'encrypted: enter its password 400$'
expect "a wrong password" "$(check_file "$work/one.nfbackup" 'falsches Passwort!')" '^Wrong password'
head -c 3000 "$work/one.nfbackup" >"$work/short.nfbackup"
expect "a shortened file" "$(check_file "$work/short.nfbackup" "$PW")" '^Wrong password'
printf 'not a backup at all' >"$work/junk"
expect "something else" "$(check_file "$work/junk" "$PW")" '^This is not a Notiflag backup$'
head -c 1500000 /dev/zero >"$work/big"
expect "too large for BACKUP_MAX_MB" "$(code --data-binary "@$work/big" "$S/api/admin/backup/check")" '^413 The file is too large for BACKUP_MAX_MB$'
expect "an upload without sign-in is refused before it is read" "$(curl -s -o /dev/null -w '%{http_code}' --data-binary "@$work/big" "$S/api/admin/backup/check")" '^401$'
preview=$(check_file "$work/one.nfbackup" "$PW")
expect "the preview: from Vorher, what it holds and what is there now" "$(printf '%s' "$preview" | jq -c '[.backup.name,.backup.kind,.counts.rules,.current.rules,.counts.incidents,.current.incidents,.counts.integrations]')" '^\["Vorher","download",1,0,1,2,1\]$'
expect "checking changed nothing" "$(name)" '^Nachher$'

# ---- restore ----
token=$(printf '%s' "$preview" | jq -r .token)
restored=$(api -X POST "$S/api/admin/backup/restore" -d "{\"token\":\"$token\"}")
expect "restored, the state before saved" "$(printf '%s' "$restored" | jq -c '[.restored,.saved.kind]')" '^\[true,"before-restore"\]$'
expect "the settings are back" "$(name)" '^Vorher$'
expect "the rules are back, also in memory" "$(api "$S/api/admin/rules" | jq -c '[.rules[].title]')" '^\["E-Mail ist gestört"\]$'
expect "the messages are as before" "$(api "$S/api/admin/incidents" | jq -c '[.incidents[].title]')" '^\["Wartung"\]$'
expect "desktops see the restored messages" "$(curl -fsS -H "Authorization: Bearer $C" "$S/api/client/state?computer=PC1&user=anna" | jq -c '[.incidents[].title]')" '^\["Wartung"\]$'
curl -fsS -X POST "$S/api/hooks/$hook" -H 'Content-Type: application/json' -d '{"status":"CRIT","host":"mail01","service":"SMTP"}' >/dev/null
expect "the integration still works, with the restored rule" "$(api "$S/api/admin/incidents" | jq -c '[.incidents[].title]|sort')" '^\["E-Mail ist gestört","Wartung"\]$'
expect "the token is used up" "$(code -X POST -H 'Content-Type: application/json' -d "{\"token\":\"$token\"}" "$S/api/admin/backup/restore")" '^409 The checked backup is no longer available'
expect "the restore is logged" "$(grep -c 'database restored by api' "$work/server.log")" '^1$'

# ---- back to the state before, from the folder ----
before=$(printf '%s' "$restored" | jq -r .saved.name)
expect "it is in the folder" "$(api "$S/api/admin/backups" | jq -r '.files[].name')" "$before"
t2=$(api -X POST "$S/api/admin/backups/$before/check" | jq -r .token)
api -X POST "$S/api/admin/backup/restore" -d "{\"token\":\"$t2\"}" >/dev/null
expect "the state before is back" "$(name) $(api "$S/api/admin/rules" | jq '.rules|length')" '^Nachher 0$'
expect "and that restore was saved too" "$(api "$S/api/admin/backups" | jq '[.files[]|select(.kind=="before-restore")]|length')" '^2$'

# ---- stored backups ----
manual=$(api -X POST "$S/api/admin/backups" | jq -r .file.name)
expect "a backup on the server" "$manual" '^notiflag-manual-[0-9-]*\.zip$'
expect "a stored backup unencrypted needs no password" "$(curl -sS -H "Authorization: Bearer $A" --data-binary "@$work/data/backups/$manual" "$S/api/admin/backup/check" | jq -r .backup.name)" '^Nachher$'
download "{\"password\":\"$PW\",\"name\":\"$manual\"}" "$work/two.nfbackup"
expect "a stored backup is downloaded encrypted" "$(head -c 15 "$work/two.nfbackup")" '^NOTIFLAG BACKUP$'
expect "unknown names" "$(code -X POST "$S/api/admin/backups/notiflag-manual-2000-01-01-000000.zip/check")" '^404 There is no such backup'
expect "no way out of the folder" "$(code -X DELETE "$S/api/admin/backups/..%2Fnotiflag.sqlite")" '^404 '
api -X DELETE "$S/api/admin/backups/$manual" >/dev/null
expect "deleted" "$(api "$S/api/admin/backups" | jq --arg n "$manual" '[.files[]|select(.name==$n)]|length')" '^0$'

# ---- automatic backups ----
for _ in $(seq 1 30); do [ -n "$(ls "$work/data/backups" | grep auto || true)" ] && break; sleep 1; done
expect "an automatic backup after the start" "$(api "$S/api/admin/backups" | jq -r '[.files[]|select(.kind=="auto")]|length')" '^1$'
expect "no leftovers of snapshots in the folder" "$(ls -a "$work/data/backups" | grep -c '^\.snapshot\|\.part$' || true)" '^0$'
# The one check not followed by a restore waits for it (half an hour).
expect "a checked backup waits for its restore" "$(ls -a "$work/data/backups" | grep -c '^\.pending-' || true)" '^1$'
echo "all backup checks passed"
