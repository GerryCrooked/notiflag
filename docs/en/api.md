---
id: api
title: API
seo_title: REST API: send messages via HTTP – Notiflag Docs
description: HTTP API of the Notiflag server: send messages from scripts, receive monitoring webhooks, read and change settings, groups and status.
lang: en
slug: api
order: 15
---

# API

Everything the web UI does is available over HTTP. All calls speak JSON.

## Authentication

| Area | Authentication |
|---|---|
| `/api/admin/…` | `Authorization: Bearer <ADMIN_TOKEN>` – actions appear in the history as *API* –, or the web UI's session cookie |
| `/api/hooks/…` | A source's token (see [Connect your monitoring](monitoring.md#generic-format)) |
| `/api/client/…`, `/api/sounds/…` | `Authorization: Bearer <CLIENT_TOKEN>` |
| `/health`, `/api/meta` | none |

Errors answer with an HTTP status and a short text, e.g. `400 Title required (max. 120 characters)`.

## Messages

| Call | Effect |
|---|---|
| `GET /api/admin/incidents` | The latest 200 messages |
| `POST /api/admin/incidents` | Publish a message |
| `PUT /api/admin/incidents/{id}` | From 0.14 on: [change a message](#change-a-message) that is on screen or planned |
| `POST /api/admin/incidents/{id}/resolve` | Resolve |
| `POST /api/admin/incidents/{id}/publish` | Approve a waiting message. From 0.14 on optionally with `{"title","message","severity","targets","rule":{"pattern"}}`: what is left out stays, `"targets":[]` means everyone. `rule` also creates a rule for the source, both or neither; the pattern has to fit the alert. Answers with `rule` (`id`). 404: no longer waiting, 409: a rule already covers the alert |
| `DELETE /api/admin/incidents/{id}` | Delete, or discard a waiting message |

Create a message:

```bash
curl -X POST https://status.example.com/api/admin/incidents \
  -H "Authorization: Bearer $ADMIN_TOKEN" -H 'Content-Type: application/json' \
  -d '{"title":"Maintenance tonight","message":"ERP offline 8-9 pm","severity":"info",
       "targets":["host:PC-ACC-*","team:Accounting"],"starts_at":1795190400,"ends_at":1795194000}'
```

| Field | Required | Meaning |
|---|---|---|
| `title` | yes | At most 120 characters |
| `message` | | At most 1500 characters |
| `severity` | | `error` (default), `warning`, `info` |
| `targets` | | Empty = everyone. Otherwise up to 50 entries `kind:value`: `host:<pattern>`, `team:<notification group>`, with Active Directory `group:<DN>`, `ou:<DN>`, `user:<sign-in name>`, with Entra ID `entra-group:<object ID>`, `entra-user:<object ID>` |
| `starts_at` | | Unix seconds; show only from then |
| `ends_at` | | Unix seconds; resolve automatically then |

A message in the answer and in the list:

```json
{ "id": "6f1c…", "title": "Maintenance tonight", "message": "…", "severity": "info",
  "targets": ["host:PC-ACC-*"], "status": "active", "source": "manual", "ext_key": null,
  "created_at": 1795170000, "starts_at": 1795190400, "ends_at": 1795194000, "resolved_at": null,
  "created_by": "api", "approved_by": null, "resolved_by": null }
```

`reached` (from 0.14 on, only in the list): on how many desks the message arrived; `null` if nobody counted (not begun yet,
silent alarm, older version). `status`: `draft` (waiting for approval), `active`, `resolved`, `discarded`. `severity` can also be `alarm` for alarms.
`created_by` / `resolved_by`: user name, `admin`, `api`, `monitoring:<source>`, `hub:<hub>`,
`alarm:<user>@<computer>` or `schedule`.

### Change a message

`PUT /api/admin/incidents/{id}` (from 0.14 on) takes `title`, `message`, `severity`, `starts_at` and `ends_at`. What is left
out stays. `"ends_at": null` removes the end. `starts_at` works only while the message is planned; `null` means now.

```bash
curl -X PUT https://status.example.com/api/admin/incidents/6f1c… \
  -H "Authorization: Bearer $ADMIN_TOKEN" -H 'Content-Type: application/json' \
  -d '{"message":"Back from 3 pm.","version":0}'
```

`version` is optional: if it is not the `version` from the list, somebody has changed the message meanwhile and the answer
is 409. Without the field the last change wins. 400 for other `targets`, silent alarms and messages from the service
provider, 404 if the message is over. The list adds `version`, `changed_by` and `changed_at`.

## Monitoring

| Call | Effect |
|---|---|
| `POST /api/hooks/{token}` (or `/api/hooks` with bearer token or `?token=`) | Report a problem or recovery – format in [Connect your monitoring](monitoring.md#generic-format) |
| `GET /api/admin/integrations` | Sources (the rules are under [Rules](#rules) from 0.11.0) |
| `POST /api/admin/integrations` | `{"name","unmatched":"draft\|publish\|ignore","delay_seconds","targets"}` – the answer contains `token` once |
| `PUT /api/admin/integrations/{id}` | Change the same fields; omitted ones keep their value, the token stays |
| `DELETE /api/admin/integrations/{id}` | Delete a source |
| `POST /api/admin/integrations/{id}/token` | New address (from 0.14 on): `{"token"}`, once. The old token stops working at once |
| `GET /api/admin/integrations/export` | [Sources as a file](monitoring.md#export-and-import-sources) (from 0.14 on), without tokens |
| `POST /api/admin/integrations/import` | `{"file","existing":"skip\|update","apply","base"}` (from 0.14 on). Without `apply` only a preview: `new`, `changed`, `unchanged`, `skipped`, `problems`, `base`. With `apply`, `created` holds `id`, `name`, `token` of every new source, once |
| `GET /api/admin/inbound` | [Inbound log](monitoring.md#inbound-log) (from 0.12), last changed first: `{"entries","seq","days","max"}`. Filters: `integration`, `result` (comma-separated, e.g. `dropped,draft`), `q` (text), `limit` (up to 50000, before 0.14 up to 500); `since={seq}` returns only what changed since |
| `GET /api/admin/inbound/{id}` | One entry with `format`, `path` (steps of the decision) and `payload` (received data, cleaned) |
| `DELETE /api/admin/inbound` | Empty the inbound log: `{"deleted"}` |
| `GET /api/admin/rules/suggest?inbound={id}` or `?incident={id}` | [Make a rule from it](monitoring.md#make-a-rule-from-it) (from 0.12): the alert (`host`, `service`, `title`, `key`, `severity`, `integration_name`, from 0.14 on `source`) and `choices` with `kind` (`exact`, `host`, `service`, `title`) and `pattern`. From 0.14 on `covered` (`id`, `position`, `rule`): the rule that already covers the alert, else `null`. Saves nothing |
| `POST /api/admin/rules/check` | [Which rule applies?](monitoring.md#which-rule-applies) (from 0.12): `{"integration","host","service","title","message","severity"}` or `{"inbound":id,"integration"?}`. Answer: `event`, `integration`, `result`, `rule` (`position`, `pattern`, from 0.14 on `name`), `path`, `incident` (`title`, `message`, `severity`, `targets`, `status`, `delay_seconds`; `null` when dropped), `open`. The same evaluation as a real alert; stores and sends nothing |
| `POST /api/admin/rules/trial` | `{"pattern","id"?,"source"?}`: how many of the latest (up to 1000) problems in the inbound log the pattern would have fitted: `{"checked","matched","earlier","position","days"}`. A rule further up takes `earlier` of them first; with `id` at the place of that rule, else at the end. With `source` (from 0.14 on) only events of that source count. Saves and sends nothing |
| `GET /api/admin/m365` | State of Microsoft 365 service health |

## Settings, groups, sounds

| Call | Effect |
|---|---|
| `GET /api/admin/settings`, `PUT /api/admin/settings` | All settings as one object (read, change, write back). From 0.13.2, settings missing in the request stay as they are; before, they went back to their defaults. The rules of the silent alarm are not part of it from 0.11.0, see [Rules](#rules); an `alarm_rules` sent along is ignored |
| `GET /api/admin/alarm/rule?computer=&user=` | Which rule would apply, with recipients, escalation and fallback; sends nothing |
| `POST /api/admin/alarm/test/raise` `{"computer","user"}` | Test alarm as if from this computer; `user` is optional |
| `PUT /api/admin/logo` (raw image bytes), `DELETE /api/admin/logo` | Logo |
| `GET /api/admin/sounds`, `PUT /api/admin/sounds/{kind}` (WAV), `DELETE /api/admin/sounds/{kind}` | Own sounds; `{kind}` = `alarm`, `error`, `warning`, `info`, `resolved` |
| `GET /api/admin/teams`, `POST /api/admin/teams` `{"name","targets","shared"}`, `PUT/DELETE /api/admin/teams/{id}` | Notification groups. `shared`: shared with the service provider; left out, it is `false` for a new group and unchanged for an existing one. `DELETE` answers 409 while settings, a rule, a source or an open message uses the group. A new name applies in all of them at once |
| `GET /api/admin/targets` | Recipient suggestions: computers, groups, OUs, users, notification groups |
| `POST /api/admin/reach` `{"recipients":[["team:Finance"],["host:PC-*","user:anna"],[]]}` | From 0.14 on: [how many desks](recipients.md#how-many-desks) each list reaches right now, nobody twice: `{"reach":[{"count":12,"unknown":[]},…]}`. Empty list = everyone. `unknown` names recipients whose members the server does not know; `count` then covers only the rest. At most 200 lists of 50 recipients each |
| `GET /api/admin/favourites` | From 0.14 on: [favourites](recipients.md#favourites) in their order: `{"favourites":[{"target","found"}],"max":8}`. `found: false` = no longer exists |
| `POST /api/admin/favourites` `{"target","star":true}`, `{"target","star":false}` or `{"target","move":-1}` | Give or take a star, or move it (negative = to the front). Answers with the new list; 409 when all 8 are taken |
| `POST /api/admin/targets/check` `{"targets":["team:Finance"]}` | From 0.14 on: which of these recipients no longer exist: `{"gone":[…]}`. Computers always count as existing |
| `GET /api/admin/templates` | From 0.14 on: [templates](messages.md#templates) in their order: `{"templates":[{"id","name","title","message","severity","recipients","targets"}],"max":50}` |
| `POST /api/admin/templates`, `PUT /api/admin/templates/{id}`, `DELETE /api/admin/templates/{id}` | Create, replace, delete a template. `recipients`: `choose` (when sending), `all` or `list` (those in `targets`); without the field it depends on whether `targets` is empty – empty means `choose` here, not everyone. Answers with the new list; 409 for a name in use or when there are 50 already |
| `POST /api/admin/templates/{id}/move` `{"by":-1}` | Move it (negative = to the front) |
| `POST /api/admin/templates/examples` | Add the examples whose names are not taken |

## Rules

From 0.11.0 both kinds of rules have the same calls. `{base}` is `/api/admin/alarm/rules` for the
[rules of the silent alarm](silent-alarm.md#rules-other-recipients-depending-on-who-raises-it) and `/api/admin/rules` for
[monitoring rules](monitoring.md#rules). Fields: see [Import and export rules](rules-import-export.md#file-format).
At most 5000 rules of each kind; every change applies at once.

From 0.14 on monitoring rules have `name` and `source`: the `id` of the one source, empty or missing = all. In files
(`export`, `import`) it holds the name of the source. An unknown source is refused with 400. If one of the two fields is
missing in a `PUT`, the old value stays: an older script does not turn a rule for one source into one for all.
`GET /api/admin/rules` lists under `gone_sources` the names of deleted sources that rules still name.

| Call | Effect |
|---|---|
| `GET {base}` | `{"rules":[…],"max":5000}` in the order they are tried |
| `POST {base}` | Add a rule at the end; answer: all rules |
| `PUT {base}/{id}`, `DELETE {base}/{id}` | Change or delete one rule |
| `PUT {base}` `{"rules":[…]}` | Replace all rules in this order (as in 0.10 for the silent alarm) |
| `POST {base}/move` `{"id","to"}` | Move a rule to position `to` (from 0) |
| `POST {base}/arrange` `{"ids"\|"folder","into","before","name","keep","base","apply"}` | Move rules (`ids`) or a whole folder (`folder`) into the folder `into` (`""` = top), in front of the rule `before`, or without it to the end of `into`. With `name` the folder gets a new name, with `keep` it stays in its place (renaming). Without `"apply": true` nothing is stored; the answer names in `new_never` the rules that would then never apply. `base` from this preview: if the list changed since, 409 |
| `POST {base}/bulk` `{"ids","action":"on\|off\|tag","tag"}` | Switch several rules on or off, or give them a keyword. Answer: `changed`, `snapshot` |
| `POST {base}/export` `{"ids"}` | Only these rules as a file (a folder, or what a filter shows) |
| `POST {base}/delete` `{"ids":[…]}` | Delete several rules; answer contains `deleted` |
| `GET {base}/snapshots` | The last 10 states of the list, newest first: `id`, `created_at`, `trigger` (`import`, `delete`, `delete_shown`, `replace`, `restore`, `bulk`), `actor`, `count` |
| `POST {base}/snapshots/{id}/restore` | Put a state back (the current list is saved first). Answer: `restored`; if `false`, nothing changed and `problems` and `missing_teams` say why |
| `GET {base}/export` | The rules as a file to download |
| `GET {base}/ai-template?lang=de\|en` | The [AI template](rules-import-export.md#ai-template) as a ZIP: prompt, JSON schema, example, notes. Without `lang` or for another language: English |
| `POST {base}/import` `{"file","mode":"replace\|append\|sync","delete_missing","tag","base","apply"}` | Check an import, and with `"apply": true` store it if there is no problem. `file`: an exported file or the bare list. Answer: `applied`, `total`, `before`, `after`, `problems` (`index` from 0 in the file, `rule`, `error`), `new`, `changed` (`index`, `rule`, `fields` with `field`, `old`, `new`), `unchanged`, `missing`, `base`. Without `mode`: `replace`. `sync` matches by name or pattern; `base` from the preview: if the list changed since, 409 and nothing is stored |

Before it stores a list, the server puts the rules of each folder together, where the folder's first rule is: the
order of `GET {base}` is always the order the rules are tried in, and the tree fully opened.

Every answer with the list of rules, and the import preview, also contains `never`: the rules that never apply because
an earlier one takes everything they would take (`id`, `position` from 1, `rule`, `by_id`, `by_position`, `by_rule`). It
blocks nothing.

Deleting, replacing, `delete`, `bulk` and an applied import answer with `snapshot`: the id of the state saved before, for an
undo (`null` if the list did not change).

## Entra ID

Only with `ENTRA_ENABLED=yes`, see [Entra ID](entra-id.md).

| Call | Effect |
|---|---|
| `GET /api/admin/entra` | Configuration, last sync (`last_sync`, `stale`, `last_error`) and the recipients in use with member count and error |
| `POST /api/admin/entra/test` | Signs in and tries each permission once. `ok`, otherwise `sign_in` or `checks[].error` with Microsoft's complete error text |
| `GET /api/admin/entra/search?kind=group\|user&q=…` | Up to 25 results with object ID and name, from 2 characters |
| `GET /api/admin/entra/members?target=entra-group:<ID>` | Whom a recipient reaches: name, sign-in name and the computers on which the account was last verified (at most 999, `more` = there are others). Names are read live for this and not stored |

## Backup

See [Backup and restore](server-installation.md#backup-and-restore).

| Call | Effect |
|---|---|
| `GET /api/admin/backups` | Backups on the server (`name`, `kind` = `auto`, `manual` or `before-restore`, `size`, `created_at`), plus `keep`, `dir`, `max_mb` and `min_password` |
| `POST /api/admin/backups` | Save a backup on the server now |
| `DELETE /api/admin/backups/{name}` | Delete a backup on the server |
| `POST /api/admin/backup/download` `{"password","name"}` | Encrypted backup (`.nfbackup`) of the current state, with `name` that of a backup on the server. Without a password of at least 10 characters: 400 |
| `POST /api/admin/backup/check` (the file as raw data; the password Base64-encoded in the header `X-Backup-Password`) | Checks a backup and keeps it ready for 30 minutes. Answer: `token`, `backup` (version, time, name), `counts` (in the backup) and `current` (now). An unencrypted ZIP from the backup folder needs no password. Too large for `BACKUP_MAX_MB`: 413 |
| `POST /api/admin/backups/{name}/check` | The same for a backup on the server |
| `POST /api/admin/backup/restore` `{"token"}` | Replaces all data with the checked backup. Answer with `saved`, the backup of the state before. 409 if the token has expired or was used, or another restore is running |

Downloading a backup from a script, the password from an environment variable:

```bash
jq -n --arg p "$BACKUP_PASSWORD" '{password: $p}' |
  curl -fsS -H "Authorization: Bearer $ADMIN_TOKEN" -H 'Content-Type: application/json' -d @- \
    -o "notiflag-$(date +%F).nfbackup" https://status.example.com/api/admin/backup/download
```

## Computers, deployment, status

| Call | Effect |
|---|---|
| `GET /api/admin/computers` | Computers with the client: name, last user, client version, last contact, `entra` = Entra account verified. From 0.14 on also `signed_off_at`, `off_reason` (`signout`, `shutdown`, `sleep` or empty), `first_seen` (first contact, 0 = unknown), `terminal` and, where several users are possible, `users`. `?groups=1` adds `groups`: `[{"target","users"}]` with the number of users that belong to it |
| `GET /api/admin/computers/{name}` | From 0.14: one computer with `connected` and `users`: per user `user`, `entra`, `groups` and `shows` (the messages on screen right now). With nobody connected it is the last user, without messages |
| `GET /api/admin/deploy` | Client token, `has_msi`, `msi_version` and from 0.14 on `recent`: the five computers added last within 30 days |
| `GET /api/admin/overdue` | [Computers that stopped reporting](windows-client.md#computers-that-stopped-reporting): `minutes` (setting `overdue_minutes`), `active` = computers active in the last 24 hours, `computers` with `computer`, `user`, `version`, `last_seen` and `groups` (recipient groups of the last user) |
| `GET /api/admin/client.msi` | The installer |
| `GET /api/admin/client.mst?server=https://…` | Transform with address and client token |
| `GET /api/admin/client-package.zip?server=https://…` | ZIP with installer, `install.cmd`, `uninstall.cmd` and `Notiflag.mst` for this server |
| `GET /api/admin/license` | License state |
| `GET /api/admin/uplink` | Hub connection state |
| `GET /health` | `ok` when the server runs |
| `GET /api/meta` | Version, name, mode (`standalone` or `directory`), `signed_in` for the session cookie sent along |

## For clients

The Windows client uses these calls; they are listed for completeness.

| Call | Effect |
|---|---|
| `GET /api/client/state?user=&computer=&version=&rev=&wait=&terminal=` | What a desktop should show; long-poll up to `wait` seconds (at most 55). `terminal` from 0.14: `1` on a terminal server, otherwise `0` |
| `POST /api/client/alarm` `{"user","computer","device"}` | Silent alarm (only when switched on); `device` from 0.14, optional: the computer in front of a Remote Desktop session |
| `POST /api/client/bye?user=&computer=&version=&reason=` | The session ends on purpose (sign-out, shutdown, sleep); from 0.13. The computer counts as signed off once no other session is left there. `reason` from 0.14: `signout`, `shutdown` or `sleep`; anything else counts as no reason |
| `GET /api/sounds/{kind}` | An uploaded sound |
