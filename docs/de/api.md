---
id: api
title: API
seo_title: REST-API: Meldungen per HTTP senden – Notiflag Doku
description: HTTP-API des Notiflag-Servers: Meldungen per Skript senden, Monitoring-Webhooks empfangen, Einstellungen, Gruppen und Zustand abfragen.
lang: de
slug: api
order: 15
---

# API

Alles, was die Weboberfläche kann, geht auch per HTTP. Alle Aufrufe sprechen JSON.

## Anmeldung

| Bereich | Anmeldung |
|---|---|
| `/api/admin/…` | `Authorization: Bearer <ADMIN_TOKEN>` – Aktionen erscheinen in der Historie als *API* –, oder das Sitzungs-Cookie der Weboberfläche |
| `/api/hooks/…` | Token einer Quelle (siehe [Monitoring anbinden](monitoring.md#allgemeines-format)) |
| `/api/client/…`, `/api/sounds/…` | `Authorization: Bearer <CLIENT_TOKEN>` |
| `/health`, `/api/meta` | keine |

Fehler antworten mit einem HTTP-Status und einem kurzen Text, z. B. `400 Title required (max. 120 characters)`.

## Meldungen

| Aufruf | Wirkung |
|---|---|
| `GET /api/admin/incidents` | Die letzten 200 Meldungen |
| `POST /api/admin/incidents` | Meldung veröffentlichen |
| `PUT /api/admin/incidents/{id}` | Ab 0.14: laufende oder geplante Meldung [ändern](#eine-meldung-ändern) |
| `POST /api/admin/incidents/{id}/resolve` | Als behoben markieren (stiller Alarm: entwarnen) |
| `POST /api/admin/incidents/{id}/publish` | Wartende Meldung freigeben. Ab 0.14 wahlweise mit `{"title","message","severity","targets","rule":{"pattern"}}`: Weggelassenes bleibt, `"targets":[]` bedeutet alle. `rule` legt dazu eine Regel für die Quelle an, beides oder nichts; das Muster muss zum Alarm passen. Antwort mit `rule` (`id`). 404: wartet nicht mehr, 409: Eine Regel deckt den Alarm schon ab |
| `DELETE /api/admin/incidents/{id}` | Löschen bzw. wartende Meldung verwerfen |

Eine Meldung anlegen:

```bash
curl -X POST https://status.example.com/api/admin/incidents \
  -H "Authorization: Bearer $ADMIN_TOKEN" -H 'Content-Type: application/json' \
  -d '{"title":"Wartung heute Abend","message":"ERP 20-21 Uhr offline","severity":"info",
       "targets":["host:PC-BUCH-*","team:Buchhaltung"],"starts_at":1795190400,"ends_at":1795194000}'
```

| Feld | Pflicht | Bedeutung |
|---|---|---|
| `title` | ja | Höchstens 120 Zeichen |
| `message` | | Höchstens 1500 Zeichen |
| `severity` | | `error` (Standard), `warning`, `info` |
| `targets` | | Leer = alle. Sonst bis zu 50 Einträge `art:wert`: `host:<Muster>`, `team:<Benachrichtigungsgruppe>`, mit Active Directory `group:<DN>`, `ou:<DN>`, `user:<Anmeldename>`, mit Entra ID `entra-group:<Objekt-ID>`, `entra-user:<Objekt-ID>` |
| `starts_at` | | Unix-Sekunden; erst ab dann anzeigen |
| `ends_at` | | Unix-Sekunden; dann automatisch beenden |

Eine Meldung in der Antwort und in der Liste:

```json
{ "id": "6f1c…", "title": "Wartung heute Abend", "message": "…", "severity": "info",
  "targets": ["host:PC-BUCH-*"], "status": "active", "source": "manual", "ext_key": null,
  "created_at": 1795170000, "starts_at": 1795190400, "ends_at": 1795194000, "resolved_at": null,
  "created_by": "api", "approved_by": null, "resolved_by": null }
```

`reached` (ab 0.14, nur in der Liste): an wie vielen Arbeitsplätzen die Meldung angekommen ist; `null`, wenn nicht gezählt
wurde (noch nicht begonnen, stiller Alarm, ältere Version). `status`: `draft` (wartet auf Freigabe), `active`, `resolved`, `discarded`. `severity` kann bei Alarmen auch `alarm`
sein. `created_by` / `resolved_by`: Benutzername, `admin`, `api`, `monitoring:<Quelle>`, `hub:<Hub>`,
`alarm:<benutzer>@<computer>` oder `schedule`.

### Eine Meldung ändern

`PUT /api/admin/incidents/{id}` (ab 0.14) nimmt `title`, `message`, `severity`, `starts_at` und `ends_at`. Was fehlt, bleibt.
`"ends_at": null` nimmt das Ende weg. `starts_at` geht nur, solange die Meldung geplant ist; `null` heißt sofort.

```bash
curl -X PUT https://status.example.com/api/admin/incidents/6f1c… \
  -H "Authorization: Bearer $ADMIN_TOKEN" -H 'Content-Type: application/json' \
  -d '{"message":"Ab 15 Uhr wieder da.","version":0}'
```

`version` ist wahlweise: Steht dort nicht die `version` aus der Liste, hat jemand die Meldung inzwischen geändert, und die
Antwort ist 409. Ohne das Feld gilt die letzte Änderung. 400 bei anderen `targets`, stillen Alarmen und Meldungen vom
Dienstleister, 404, wenn die Meldung beendet ist. Die Liste nennt dazu `version`, `changed_by` und `changed_at`.

## Monitoring

| Aufruf | Wirkung |
|---|---|
| `POST /api/hooks/{token}` (oder `/api/hooks` mit Bearer-Token oder `?token=`) | Problem oder Erholung melden – Format unter [Monitoring anbinden](monitoring.md#allgemeines-format) |
| `GET /api/admin/integrations` | Quellen (die Regeln stehen ab 0.11.0 unter [Regeln](#regeln)) |
| `POST /api/admin/integrations` | `{"name","unmatched":"draft\|publish\|ignore","delay_seconds","targets"}` – Antwort enthält einmalig `token` |
| `PUT /api/admin/integrations/{id}` | Dieselben Felder ändern; weggelassene behalten ihren Wert, der Token bleibt |
| `DELETE /api/admin/integrations/{id}` | Quelle löschen |
| `POST /api/admin/integrations/{id}/token` | Neue Adresse (ab 0.14): `{"token"}`, einmalig. Der alte Token gilt sofort nicht mehr |
| `GET /api/admin/integrations/export` | [Quellen als Datei](monitoring.md#quellen-exportieren-und-importieren) (ab 0.14), ohne Token |
| `POST /api/admin/integrations/import` | `{"file","existing":"skip\|update","apply","base"}` (ab 0.14). Ohne `apply` nur Vorschau: `new`, `changed`, `unchanged`, `skipped`, `problems`, `base`. Mit `apply` enthält `created` einmalig je neuer Quelle `id`, `name`, `token` |
| `GET /api/admin/inbound` | [Eingangsprotokoll](monitoring.md#eingangsprotokoll) (ab 0.12), zuletzt Geändertes zuerst: `{"entries","seq","days","max"}`. Filter: `integration`, `result` (mit Kommas, z. B. `dropped,draft`), `q` (Text), `limit` (bis 50000, vor 0.14 bis 500); `since={seq}` liefert nur, was sich seitdem geändert hat |
| `GET /api/admin/inbound/{id}` | Ein Eintrag mit `format`, `path` (Schritte der Entscheidung) und `payload` (empfangene Daten, bereinigt) |
| `DELETE /api/admin/inbound` | Eingangsprotokoll leeren: `{"deleted"}` |
| `GET /api/admin/rules/suggest?inbound={id}` oder `?incident={id}` | [Regel daraus machen](monitoring.md#regel-daraus-machen) (ab 0.12): der Alarm (`host`, `service`, `title`, `key`, `severity`, `integration_name`, ab 0.14 `source`) und `choices` mit `kind` (`exact`, `host`, `service`, `title`) und `pattern`. Ab 0.14 `covered` (`id`, `position`, `rule`): die Regel, die den Alarm schon abdeckt, sonst `null`. Speichert nichts |
| `POST /api/admin/rules/check` | [Welche Regel greift?](monitoring.md#welche-regel-greift) (ab 0.12): `{"integration","host","service","title","message","severity"}` oder `{"inbound":id,"integration"?}`. Antwort: `event`, `integration`, `result`, `rule` (`position`, `pattern`, ab 0.14 `name`), `path`, `incident` (`title`, `message`, `severity`, `targets`, `status`, `delay_seconds`; `null` bei verworfen), `open`. Dieselbe Auswertung wie ein echter Alarm; speichert und sendet nichts |
| `POST /api/admin/rules/trial` | `{"pattern","id"?,"source"?}`: Auf wie viele der letzten (bis 1000) Probleme im Eingangsprotokoll das Muster gepasst hätte: `{"checked","matched","earlier","position","days"}`. `earlier` fängt schon eine Regel weiter oben ab; mit `id` an der Stelle dieser Regel, sonst am Ende. Mit `source` (ab 0.14) zählen nur Ereignisse dieser Quelle. Speichert und sendet nichts |
| `GET /api/admin/m365` | Zustand von Microsoft 365 Service Health |

## Einstellungen, Gruppen, Töne

| Aufruf | Wirkung |
|---|---|
| `GET /api/admin/settings`, `PUT /api/admin/settings` | Alle Einstellungen als ein Objekt (lesen, ändern, zurückschreiben). Ab 0.13.2 bleiben Einstellungen, die beim Schreiben fehlen, wie sie sind; vorher fielen sie auf den Standard zurück. Die Regeln des stillen Alarms gehören ab 0.11.0 nicht mehr dazu, siehe [Regeln](#regeln); ein mitgeschicktes `alarm_rules` wird ignoriert |
| `GET /api/admin/alarm/rule?computer=&user=` | Welche Regel greifen würde, mit Empfängern, Eskalation und Ersatzempfängern; sendet nichts |
| `POST /api/admin/alarm/test/raise` `{"computer","user"}` | Probealarm wie von diesem Computer; `user` ist optional |
| `PUT /api/admin/logo` (Rohdaten des Bildes), `DELETE /api/admin/logo` | Logo |
| `GET /api/admin/sounds`, `PUT /api/admin/sounds/{art}` (WAV), `DELETE /api/admin/sounds/{art}` | Eigene Töne; `{art}` = `alarm`, `error`, `warning`, `info`, `resolved` |
| `GET /api/admin/teams`, `POST /api/admin/teams` `{"name","targets","shared"}`, `PUT/DELETE /api/admin/teams/{id}` | Benachrichtigungsgruppen. `shared`: für den Dienstleister freigegeben; ohne Angabe bei neuen Gruppen `false`, beim Ändern unverändert. `DELETE` antwortet mit 409, solange Einstellungen, eine Regel, eine Quelle oder eine offene Meldung die Gruppe verwendet. Ein neuer Name gilt dort überall sofort |
| `GET /api/admin/targets` | Vorschläge für Empfänger: Computer, Gruppen, OUs, Benutzer, Benachrichtigungsgruppen |
| `POST /api/admin/reach` `{"recipients":[["team:Buchhaltung"],["host:PC-*","user:anna"],[]]}` | Ab 0.14: [wie viele Arbeitsplätze](empfaenger.md#wie-viele-arbeitsplätze) jede Liste gerade erreicht, niemand doppelt: `{"reach":[{"count":12,"unknown":[]},…]}`. Leere Liste = alle. `unknown` nennt Empfänger, deren Mitglieder der Server nicht kennt; `count` zählt dann nur den Rest. Höchstens 200 Listen mit je 50 Empfängern |
| `GET /api/admin/favourites` | Ab 0.14: [Favoriten](empfaenger.md#favoriten) in ihrer Reihenfolge: `{"favourites":[{"target","found"}],"max":8}`. `found: false` = gibt es nicht mehr |
| `POST /api/admin/favourites` `{"target","star":true}`, `{"target","star":false}` oder `{"target","move":-1}` | Stern geben, wegnehmen oder verschieben (negativ = nach vorn). Antwort: die neue Liste; 409, wenn alle 8 vergeben sind |
| `POST /api/admin/targets/check` `{"targets":["team:Buchhaltung"]}` | Ab 0.14: welche dieser Empfänger es nicht mehr gibt: `{"gone":[…]}`. Computer gelten immer als vorhanden |
| `GET /api/admin/templates` | Ab 0.14: [Vorlagen](meldungen.md#vorlagen) in ihrer Reihenfolge: `{"templates":[{"id","name","title","message","severity","recipients","targets"}],"max":50}` |
| `POST /api/admin/templates`, `PUT /api/admin/templates/{id}`, `DELETE /api/admin/templates/{id}` | Vorlage anlegen, ersetzen, löschen. `recipients`: `choose` (beim Senden wählen), `all` oder `list` (die in `targets`); ohne das Feld entscheidet, ob `targets` leer ist – leer heißt hier `choose`, nicht alle. Antwort: die neue Liste; 409 bei doppeltem Namen oder wenn schon 50 da sind |
| `POST /api/admin/templates/{id}/move` `{"by":-1}` | Verschieben (negativ = nach vorn) |
| `POST /api/admin/templates/examples` | Die Beispiele hinzufügen, deren Namen noch frei sind |

## Regeln

Ab 0.11.0 haben beide Arten von Regeln dieselben Aufrufe. `{basis}` ist `/api/admin/alarm/rules` für die
[Regeln des stillen Alarms](stiller-alarm.md#regeln-andere-empfänger-je-nach-auslöser) und `/api/admin/rules` für die
[Monitoring-Regeln](monitoring.md#regeln). Felder: siehe [Regeln importieren und exportieren](regeln-import-export.md#dateiformat).
Höchstens 5000 Regeln je Art; jede Änderung gilt sofort.

Monitoring-Regeln haben ab 0.14 `name` und `source`: die `id` der einen Quelle, leer oder fehlend = alle. In Dateien
(`export`, `import`) steht dort der Name der Quelle. Eine unbekannte Quelle wird mit 400 abgelehnt. Fehlt eines der beiden
Felder bei `PUT`, bleibt der alte Wert: Ein älteres Skript macht so aus einer Regel für eine Quelle keine für alle.
`GET /api/admin/rules` nennt unter `gone_sources` die Namen gelöschter Quellen, die noch in Regeln stehen.

| Aufruf | Wirkung |
|---|---|
| `GET {basis}` | `{"rules":[…],"max":5000}` in der Reihenfolge, in der sie probiert werden |
| `POST {basis}` | Regel am Ende hinzufügen; Antwort: alle Regeln |
| `PUT {basis}/{id}`, `DELETE {basis}/{id}` | Eine Regel ändern oder löschen |
| `PUT {basis}` `{"rules":[…]}` | Alle Regeln in dieser Reihenfolge ersetzen (wie in 0.10 beim stillen Alarm) |
| `POST {basis}/move` `{"id","to"}` | Regel an Position `to` (ab 0) verschieben |
| `POST {basis}/arrange` `{"ids"\|"folder","into","before","name","keep","base","apply"}` | Regeln (`ids`) oder einen ganzen Ordner (`folder`) in den Ordner `into` (`""` = oben) verschieben, vor die Regel `before` oder ohne sie ans Ende von `into`. Mit `name` bekommt der Ordner einen neuen Namen, mit `keep` bleibt er an seinem Platz (Umbenennen). Ohne `"apply": true` wird nichts gespeichert; die Antwort nennt in `new_never` die Regeln, die danach nie greifen würden. `base` aus dieser Vorschau: Hat sich die Liste seither geändert, 409 |
| `POST {basis}/bulk` `{"ids","action":"on\|off\|tag","tag"}` | Mehrere Regeln ein- oder ausschalten oder ihnen ein Schlagwort geben. Antwort: `changed`, `snapshot` |
| `POST {basis}/export` `{"ids"}` | Nur diese Regeln als Datei (ein Ordner oder was ein Filter zeigt) |
| `POST {basis}/delete` `{"ids":[…]}` | Mehrere Regeln löschen; Antwort enthält `deleted` |
| `GET {basis}/snapshots` | Die letzten 10 Stände der Liste, neueste zuerst: `id`, `created_at`, `trigger` (`import`, `delete`, `delete_shown`, `replace`, `restore`, `bulk`), `actor`, `count` |
| `POST {basis}/snapshots/{id}/restore` | Einen Stand zurückholen (die jetzige Liste wird vorher gesichert). Antwort: `restored`; bei `false` hat sich nichts geändert, und `problems` und `missing_teams` sagen, warum |
| `GET {basis}/export` | Die Regeln als Datei zum Herunterladen |
| `GET {basis}/ai-template?lang=de\|en` | Die [KI-Vorlage](regeln-import-export.md#ki-vorlage) als ZIP: Prompt, JSON-Schema, Beispiel, Hinweise. Ohne `lang` oder bei einer anderen Sprache: Englisch |
| `POST {basis}/import` `{"file","mode":"replace\|append\|sync","delete_missing","tag","base","apply"}` | Import prüfen und mit `"apply": true` speichern, wenn es kein Problem gibt. `file`: exportierte Datei oder bloße Liste. Antwort: `applied`, `total`, `before`, `after`, `problems` (`index` ab 0 in der Datei, `rule`, `error`), `new`, `changed` (`index`, `rule`, `fields` mit `field`, `old`, `new`), `unchanged`, `missing`, `base`. Ohne `mode`: `replace`. `sync` ordnet über Name bzw. Muster zu; `base` aus der Vorschau: Hat sich die Liste seither geändert, 409 und nichts wird gespeichert |

Vor dem Speichern stellt der Server die Regeln jedes Ordners zusammen, dort, wo die erste Regel des Ordners steht: Die
Reihenfolge von `GET {basis}` ist immer die, in der probiert wird, und zugleich der ausgeklappte Baum.

Jede Antwort mit der Liste der Regeln und die Importvorschau enthalten außerdem `never`: die Regeln, die nie greifen, weil
eine frühere alles nimmt, was sie nehmen würden (`id`, `position` ab 1, `rule`, `by_id`, `by_position`, `by_rule`). Das
blockiert nichts.

Löschen, Ersetzen, `delete`, `bulk` und ein übernommener Import antworten mit `snapshot`: der id des vorher gesicherten Stands,
zum Rückgängigmachen (`null`, wenn sich die Liste nicht geändert hat).

## Entra ID

Nur mit `ENTRA_ENABLED=yes`, siehe [Entra ID](entra-id.md).

| Aufruf | Wirkung |
|---|---|
| `GET /api/admin/entra` | Konfiguration, letzter Abgleich (`last_sync`, `stale`, `last_error`) und verwendete Empfänger mit Mitgliederzahl und Fehler |
| `POST /api/admin/entra/test` | Meldet sich an und probiert jedes Recht einmal. `ok`, sonst `sign_in` oder `checks[].error` mit dem vollständigen Fehlertext von Microsoft |
| `GET /api/admin/entra/search?kind=group\|user&q=…` | Bis zu 25 Treffer mit Objekt-ID und Name, ab 2 Zeichen |
| `GET /api/admin/entra/members?target=entra-group:<ID>` | Wen ein Empfänger erreicht: Name, Anmeldename und die Computer, an denen das Konto zuletzt geprüft wurde (höchstens 999, `more` = es gibt weitere). Namen werden dafür live gelesen und nicht gespeichert |

## Sicherung

Siehe [Sichern und Wiederherstellen](server-installation.md#sichern-und-wiederherstellen).

| Aufruf | Wirkung |
|---|---|
| `GET /api/admin/backups` | Sicherungen auf dem Server (`name`, `kind` = `auto`, `manual` oder `before-restore`, `size`, `created_at`), dazu `keep`, `dir`, `max_mb` und `min_password` |
| `POST /api/admin/backups` | Jetzt eine Sicherung auf dem Server anlegen |
| `DELETE /api/admin/backups/{name}` | Eine Sicherung auf dem Server löschen |
| `POST /api/admin/backup/download` `{"password","name"}` | Verschlüsselte Sicherung (`.nfbackup`) des jetzigen Stands, mit `name` die einer Sicherung vom Server. Ohne Passwort mit mindestens 10 Zeichen: 400 |
| `POST /api/admin/backup/check` (Rohdaten der Datei; das Passwort Base64-kodiert im Header `X-Backup-Password`) | Prüft eine Sicherung und hält sie 30 Minuten bereit. Antwort: `token`, `backup` (Version, Zeit, Name), `counts` (in der Sicherung) und `current` (jetzt). Eine unverschlüsselte ZIP aus dem Sicherungsordner braucht kein Passwort. Zu groß für `BACKUP_MAX_MB`: 413 |
| `POST /api/admin/backups/{name}/check` | Dasselbe für eine Sicherung vom Server |
| `POST /api/admin/backup/restore` `{"token"}` | Ersetzt alle Daten durch die geprüfte Sicherung. Antwort mit `saved`, der Sicherung des Stands davor. 409, wenn das Token abgelaufen oder verbraucht ist oder gerade eine andere Wiederherstellung läuft |

Eine Sicherung per Skript herunterladen, das Passwort aus einer Umgebungsvariablen:

```bash
jq -n --arg p "$BACKUP_PASSWORD" '{password: $p}' |
  curl -fsS -H "Authorization: Bearer $ADMIN_TOKEN" -H 'Content-Type: application/json' -d @- \
    -o "notiflag-$(date +%F).nfbackup" https://status.example.com/api/admin/backup/download
```

## Computer, Verteilung, Zustand

| Aufruf | Wirkung |
|---|---|
| `GET /api/admin/computers` | Computer mit Client: Name, letzter Benutzer, Client-Version, letzter Kontakt, `entra` = Entra-Konto geprüft. Ab 0.14 auch `signed_off_at`, `off_reason` (`signout`, `shutdown`, `sleep` oder leer), `first_seen` (erster Kontakt, 0 = unbekannt), `terminal` und, wo mehrere Benutzer möglich sind, `users`. Mit `?groups=1` kommt `groups` dazu: `[{"target","users"}]` mit der Zahl der Benutzer, die dazugehören |
| `GET /api/admin/computers/{name}` | Ab 0.14: ein Computer mit `connected` und `users`: je Benutzer `user`, `entra`, `groups` und `shows` (Meldungen, die er gerade sieht). Ist niemand verbunden, steht dort der letzte Benutzer ohne Meldungen |
| `GET /api/admin/deploy` | Client-Token, `has_msi`, `msi_version` und ab 0.14 `recent`: die fünf zuletzt dazugekommenen Computer der letzten 30 Tage |
| `GET /api/admin/overdue` | [Computer, die sich nicht mehr melden](windows-client.md#computer-die-sich-nicht-mehr-melden): `minutes` (Einstellung `overdue_minutes`), `active` = in den letzten 24 Stunden aktive Computer, `computers` mit `computer`, `user`, `version`, `last_seen` und `groups` (Empfänger-Gruppen des letzten Benutzers) |
| `GET /api/admin/client.msi` | Der Installer |
| `GET /api/admin/client.mst?server=https://…` | Transformationsdatei mit Adresse und Client-Token |
| `GET /api/admin/client-package.zip?server=https://…` | ZIP mit Installer, `install.cmd`, `uninstall.cmd` und `Notiflag.mst` für diesen Server |
| `GET /api/admin/license` | Zustand der Lizenz |
| `GET /api/admin/uplink` | Zustand der Hub-Verbindung |
| `GET /health` | `ok`, wenn der Server läuft |
| `GET /api/meta` | Version, Name, Modus (`standalone` oder `directory`), `signed_in` für das mitgeschickte Sitzungs-Cookie |

## Für Clients

Diese Aufrufe nutzt der Windows-Client; sie sind hier zur Vollständigkeit aufgeführt.

| Aufruf | Wirkung |
|---|---|
| `GET /api/client/state?user=&computer=&version=&rev=&wait=&terminal=` | Was ein Arbeitsplatz zeigen soll; Long-Poll bis `wait` Sekunden (höchstens 55). `terminal` ab 0.14: `1` auf einem Terminalserver, sonst `0` |
| `POST /api/client/alarm` `{"user","computer","device"}` | Stiller Alarm (nur wenn eingeschaltet); `device` ab 0.14, optional: das Gerät vor einer Remotedesktop-Sitzung |
| `POST /api/client/bye?user=&computer=&version=&reason=` | Die Sitzung endet bewusst (Abmelden, Herunterfahren, Ruhezustand); ab 0.13. Der Computer gilt als abgemeldet, sobald dort keine andere Sitzung mehr da ist. `reason` ab 0.14: `signout`, `shutdown` oder `sleep`; alles andere gilt als ohne Grund |
| `GET /api/sounds/{art}` | Ein hochgeladener Ton |
