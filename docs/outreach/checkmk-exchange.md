# Checkmk Exchange

Einreichung: https://exchange.checkmk.com/how-to-upload — Konto („register“, E-Mail bestätigen),
dann „upload new package“: **Description** (Markdown), **MKP** (erste Version), **Icon** (Auswahl).
Ein Checkmk-Entwickler testet das Paket vor der Veröffentlichung; neue Versionen über „Add Version“, ebenfalls
moderiert. Versionen nach Semantic Versioning (X.Y.Z), Start 1.0.0.

## Vor dem Hochladen klären

1. **Lizenz [PRÜFEN, Entscheidung]:** Die Checkmk-Doku zu MKPs (docs.checkmk.com, devel_mkps) nennt GPL v2 für
   Pakete. Das Repo steht unter AGPL-3.0. Da alle Rechte bei dir liegen, kannst du das Skript `integrations/checkmk/notiflag`
   zusätzlich unter GPL v2 freigeben – das wäre eine bewusste Entscheidung (ggf. Lizenzkopf im Skript).
2. **Pfad im MKP [PRÜFEN]:** Notification-Skripte liegen in `~/local/share/check_mk/notifications/`. Dass `mkp`
   diesen Teil als `notifications` erfasst, konnte ich in der aktuellen Doku nicht nachlesen → auf der Testsite
   mit `mkp template` prüfen (die Datei muss dort unter `files` → `notifications` auftauchen).
3. Regeln der Exchange laut Doku: keine Zugriffe außerhalb des Site-Verzeichnisses, keine fremden APIs.
   Das Skript schreibt nichts lokal und sendet nur an die vom Admin eingetragene Webhook-URL – passt
   **[PRÜFEN: Prüfer könnten den ausgehenden HTTP-Aufruf hinterfragen; ist bei Notification-Plugins üblich]**.

## MKP bauen (auf einer Checkmk-2.4-Testsite, als Site-User)

```bash
cp notiflag ~/local/share/check_mk/notifications/notiflag
chmod 755 ~/local/share/check_mk/notifications/notiflag
mkp template notiflag > ~/tmp/notiflag.info
# ~/tmp/notiflag.info bearbeiten (Python-Dict):
#   'title': 'Notiflag: alerts as a status bar on Windows desktops',
#   'author': 'IT-Klein',                       [PRÜFEN: Name wie gewünscht]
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
