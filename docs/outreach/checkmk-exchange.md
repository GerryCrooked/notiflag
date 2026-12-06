# Checkmk Exchange

Einreichung: https://exchange.checkmk.com/how-to-upload — Konto („register“, E-Mail bestätigen),
dann „upload new package“: **Description** (Markdown), **MKP** (erste Version), **Icon** (Auswahl).
Ein Checkmk-Entwickler testet das Paket vor der Veröffentlichung; neue Versionen über „Add Version“, ebenfalls
moderiert. Versionen nach Semantic Versioning (X.Y.Z), Start 1.0.0.

## Vor dem Hochladen klären

1. **Lizenz [ENTSCHEIDUNG]:** Die Exchange-Seite selbst nennt keine Lizenz. Die Entwickler-Doku
   (https://docs.checkmk.com/latest/en/devel_mkps.html, Abschnitt 3) sagt: „Be aware that your extension uses
   programming interfaces licensed under GPL v2 and is therefore also subject to the GPL v2 license.“
   Das Repo steht unter AGPL-3.0, und AGPL-3.0 ist mit GPL v2 nicht verträglich. **Empfehlung:** nur das Skript
   `integrations/checkmk/notiflag` zusätzlich unter GPL-2.0-or-later freigeben (Lizenzkopf
   `SPDX-License-Identifier: AGPL-3.0-or-later OR GPL-2.0-or-later` im Skript). Das Skript ist ein dünner
   Webhook-Sender ohne Produktlogik; Server und Client bleiben AGPL. Das geht nur, weil alle Rechte bei dir liegen.
2. **Pfad im MKP [PRÜFEN]:** Notification-Skripte liegen in `~/local/share/check_mk/notifications/`. Dass `mkp`
   diesen Teil als `notifications` erfasst, konnte ich in der aktuellen Doku nicht nachlesen → auf der Testsite
   mit `mkp template` prüfen (die Datei muss dort unter `files` → `notifications` auftauchen).
3. **Risiko Ablehnung:** Die Doku (devel_mkps, Abschnitt 3) sagt: „Packages that read from or write to
   directories outside a site directory, or that use APIs not provided by Checkmk, will be rejected.“
   Das Skript schreibt nichts außerhalb der Site, ruft aber die Webhook-URL des Notiflag-Servers auf. Ob das als
   „API not provided by Checkmk“ zählt, sagt die Doku nicht; Benachrichtigungs-Plugins für Slack, Teams usw.
   tun dasselbe. In der Beschreibung deshalb klar sagen: Ziel ist nur die URL, die der Admin einträgt, kein
   Dienst von uns. Wird es abgelehnt, bleibt die Anleitung auf notiflag.de der Weg.
4. Metadaten laut Doku (Abschnitt 2.4): `name`, `title`, `author`, `version` (X.Y.Z), `version.min_required`,
   `version.usable_until`, `download_url`, `description`, `files`. Ein Checkmk-Entwickler prüft jedes Paket.

## MKP bauen (auf einer Checkmk-2.4-Testsite, als Site-User)

```bash
cp notiflag ~/local/share/check_mk/notifications/notiflag
chmod 755 ~/local/share/check_mk/notifications/notiflag
mkp template notiflag > ~/tmp/notiflag.info
# ~/tmp/notiflag.info bearbeiten (Python-Dict):
#   'title': 'Notiflag: alerts as a status bar on Windows desktops',
#   'author': 'IT-Klein (Gerhard Klein)',
#   'version': '1.0.0',
#   'version.min_required': '2.3.0',            [PRÜFEN: getestet ist 2.4; Skript läuft ab 2.0]
#   'download_url': 'https://notiflag.de/en/integrations/checkmk/',
#   'description': siehe unten (Kurzfassung)
#   'files': {'notifications': ['notiflag']}
mkp package ~/tmp/notiflag.info
ls ~/var/check_mk/packages_local/          # → notiflag-1.0.0.mkp
```

Test auf einer zweiten Site: `mkp add notiflag-1.0.0.mkp && mkp enable notiflag 1.0.0`, dann Regel wie in
`integrations/checkmk/README.md` anlegen, Problem und Recovery auslösen.

## Description (Markdown, EN)

```markdown
**Notiflag** shows Checkmk problems to all users: a slim coloured bar at the edge of every Windows desktop
when a service goes CRIT or a host goes DOWN, and a green all-clear when it is OK/UP again.

This package adds the notification method **Notiflag**. It posts problem and recovery notifications as JSON
to the webhook URL of your Notiflag server; acknowledgements, downtimes and flapping are skipped.

* Python 3, no extra modules, all editions
* Tested on Checkmk 2.4 Raw (host and service problems, recoveries, wrong token, unreachable server)
* Rules in Notiflag turn `mail01/SMTP CRITICAL` into "E-mail is disrupted. We are working on it."
  Alerts without a rule wait for a one-click approval.

**Setup:** create an integration in Notiflag (*Monitoring → Add integration*), then a notification rule in
Checkmk with method *Notiflag* and the webhook URL as first parameter. Include both problem and recovery events.

Step-by-step guide: https://notiflag.de/en/integrations/checkmk/

Notiflag server is self-hosted (Docker), free up to 10 PCs. Source: https://github.com/GerryCrooked/notiflag
```

Icon: das Benachrichtigungs-/Glocken-Icon aus der Auswahl **[PRÜFEN, welche es gibt]**.
