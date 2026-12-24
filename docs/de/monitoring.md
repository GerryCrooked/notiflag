---
id: monitoring
title: Monitoring anbinden
seo_title: Monitoring anbinden: Zabbix, Checkmk, PRTG & Webhooks
description: Monitoring, RMM, Ticketsysteme und Microsoft 365 an Notiflag anbinden – Quellen, Regeln, Wartezeit, Schlüssel und Fehlersuche.
lang: de
slug: monitoring
order: 11
---

# Monitoring anbinden

Ein Problem im Monitoring öffnet eine Meldung, die Erholung beendet sie. Dazwischen entscheiden Regeln, mit
welchen Worten und an wen – und alles ohne Regel wartet auf eine Freigabe per Klick.

## Unterstützte Systeme

Die Schritt-für-Schritt-Anleitungen pro System liegen im Repository und sind derzeit auf Englisch.

| System | Anleitung | Anbindung | Getestet |
|---|---|---|---|
| Zabbix 6.0+ | [zabbix](https://github.com/GerryCrooked/notiflag/blob/main/integrations/zabbix/README.md) | Medientyp (YAML-Import) | Zabbix 7.0 |
| Checkmk 2.0+ | [checkmk](https://github.com/GerryCrooked/notiflag/blob/main/integrations/checkmk/README.md) | Benachrichtigungsskript | Checkmk 2.4 |
| PRTG | [prtg](https://github.com/GerryCrooked/notiflag/blob/main/integrations/prtg/README.md) | PowerShell-Skript oder HTTP-Aktion | PowerShell 7, ohne PRTG |
| Nagios, Naemon, Icinga | [nagios-icinga](https://github.com/GerryCrooked/notiflag/blob/main/integrations/nagios-icinga/README.md) | Shell-Skript + Kommandos | Nagios 4.5, Icinga 2.14 |
| Prometheus Alertmanager | [alertmanager](https://github.com/GerryCrooked/notiflag/blob/main/integrations/alertmanager/README.md) | `webhook_configs` | Alertmanager 0.28 |
| Grafana | [grafana](https://github.com/GerryCrooked/notiflag/blob/main/integrations/grafana/README.md) | Kontaktpunkt *Webhook* | Grafana 13 |
| Uptime Kuma | [uptime-kuma](https://github.com/GerryCrooked/notiflag/blob/main/integrations/uptime-kuma/README.md) | Benachrichtigung *Webhook* | Uptime Kuma 1.23 |
| LibreNMS | [librenms](https://github.com/GerryCrooked/notiflag/blob/main/integrations/librenms/README.md) | Alert-Transport *API* | LibreNMS 26.11 |
| Microsoft 365 Service Health *(in Entwicklung)* | [microsoft-365](https://github.com/GerryCrooked/notiflag/blob/main/integrations/microsoft-365/README.md) | App-Registrierung + 3 Zeilen in `.env`; der Server fragt selbst ab | mit nachgebauter Graph-API |
| Azure Monitor | [azure-monitor](https://github.com/GerryCrooked/notiflag/blob/main/integrations/azure-monitor/README.md) | Aktionsgruppe *Webhook* | nur nach Doku |
| Power Automate (Alarm-Mails …) | [power-automate](https://github.com/GerryCrooked/notiflag/blob/main/integrations/power-automate/README.md) | Flow mit HTTP-Aktion | nur nach Doku |
| NinjaOne *(in Entwicklung)* | [ninjaone](https://github.com/GerryCrooked/notiflag/blob/main/integrations/ninjaone/README.md) | Benachrichtigungskanal *Webhook* | nur nach Doku |
| Atera *(in Entwicklung)* | [atera](https://github.com/GerryCrooked/notiflag/blob/main/integrations/atera/README.md) | Abfrage-Skript beim Dienstleister | mit nachgebauter API |
| Datto RMM | [datto-rmm](https://github.com/GerryCrooked/notiflag/blob/main/integrations/datto-rmm/README.md) | Monitor-Webhook | nur nach Doku |
| N-able N-central | [n-able](https://github.com/GerryCrooked/notiflag/blob/main/integrations/n-able/README.md) | HTTP-XML-Benachrichtigung | nur nach Doku |
| Tactical RMM | [tactical-rmm](https://github.com/GerryCrooked/notiflag/blob/main/integrations/tactical-rmm/README.md) | Webhook im Alert-Template | nur nach Doku |
| ConnectWise, Kaseya VSA, N-sight … | [other-rmm](https://github.com/GerryCrooked/notiflag/blob/main/integrations/other-rmm/README.md) | Alarm-Mails oder Skript | – |
| Zammad | [zammad](https://github.com/GerryCrooked/notiflag/blob/main/integrations/zammad/README.md) | Webhooks + Trigger | Zammad 7.2 |
| GLPI | [glpi](https://github.com/GerryCrooked/notiflag/blob/main/integrations/glpi/README.md) | Webhooks mit Filter | GLPI 12 |
| Znuny / OTRS | [znuny-otrs](https://github.com/GerryCrooked/notiflag/blob/main/integrations/znuny-otrs/README.md) | Generic-Agent-Modul | Znuny 6.5 |
| Jira Service Management | [jira-service-management](https://github.com/GerryCrooked/notiflag/blob/main/integrations/jira-service-management/README.md) | Automation-Regeln | nur nach Doku |
| ServiceNow | [servicenow](https://github.com/GerryCrooked/notiflag/blob/main/integrations/servicenow/README.md) | Business Rule | mit nachgebauten Objekten |
| TOPdesk | [topdesk](https://github.com/GerryCrooked/notiflag/blob/main/integrations/topdesk/README.md) | Action Management | nur nach Doku |
| curl, Skripte, Backup-Jobs | [curl](https://github.com/GerryCrooked/notiflag/blob/main/integrations/curl/README.md) | `curl` oder `notiflag-notify.sh` | bash, dash, busybox |

„Getestet“ heißt: Problem und Erholung kamen aus dem echten System an einem Testserver an, die Meldung erschien und
wurde beendet. „Nur nach Doku“ heißt: Die Daten folgen der Dokumentation des Herstellers und sind gegen Notiflag
getestet, aber nicht vom Produkt selbst gesendet. Systeme ohne eigene Anleitung binden sich mit dem [allgemeinen
Format](#allgemeines-format) an.

## Doku der Hersteller

Hier steht beim Hersteller, wo du im jeweiligen System Webhook, Skript oder Kanal einrichtest. Viele Seiten gibt es nur auf
Englisch.

| System | Hersteller-Doku |
|---|---|
| Zabbix | [Webhook media type](https://www.zabbix.com/documentation/7.0/en/manual/config/notifications/media/webhook), [Import media types](https://www.zabbix.com/documentation/7.0/en/manual/xml_export_import/media), [Action operations](https://www.zabbix.com/documentation/7.0/en/manual/config/notifications/action/operation) |
| Checkmk | [Notification scripts](https://docs.checkmk.com/2.4.0/de/notifications.html#scripts), [Notification rules](https://docs.checkmk.com/2.4.0/de/notifications.html) |
| PRTG | [Notification templates](https://www.paessler.com/manuals/prtg/notification_templates), [Notification triggers](https://www.paessler.com/manuals/prtg/notification_triggers_settings), [Custom notifications](https://www.paessler.com/manuals/prtg/custom_notifications) |
| Nagios, Naemon, Icinga | [Nagios: notifications](https://assets.nagios.com/downloads/nagioscore/docs/nagioscore/4/en/notifications.html), [Nagios: command objects](https://assets.nagios.com/downloads/nagioscore/docs/nagioscore/4/en/objectdefinitions.html#command), [Icinga 2: notifications](https://icinga.com/docs/icinga-2/latest/doc/03-monitoring-basics/#notifications), [Naemon: notifications](https://www.naemon.io/documentation/usersguide/notifications.html) |
| Prometheus Alertmanager | [webhook_config](https://prometheus.io/docs/alerting/0.28/configuration/#webhook_config), [Alerting rules](https://prometheus.io/docs/prometheus/latest/configuration/alerting_rules/) |
| Grafana | [Webhook contact point](https://archive.grafana.com/docs/grafana/v13.0/alerting/configure-notifications/manage-contact-points/integrations/webhook-notifier/), [File provisioning](https://grafana.com/docs/grafana/latest/alerting/set-up/provision-alerting-resources/file-provisioning/), [Notification policies](https://grafana.com/docs/grafana/latest/alerting/configure-notifications/create-notification-policy/) |
| Uptime Kuma | [Webhook provider (source)](https://github.com/louislam/uptime-kuma/blob/1.23.16/server/notification-providers/webhook.js) |
| LibreNMS | [API transport](https://docs.librenms.org/Alerting/Transports/Api/), [Alert templates](https://docs.librenms.org/Alerting/Templates/) |
| Microsoft 365 | [Service communications API](https://learn.microsoft.com/de-de/graph/api/resources/service-communications-api-overview?view=graph-rest-1.0), [List issues](https://learn.microsoft.com/de-de/graph/api/serviceannouncement-list-issues?view=graph-rest-1.0), [Register an app](https://learn.microsoft.com/de-de/entra/identity-platform/quickstart-register-app) |
| Azure Monitor | [Action groups](https://learn.microsoft.com/de-de/azure/azure-monitor/alerts/action-groups), [Common alert schema](https://learn.microsoft.com/de-de/azure/azure-monitor/alerts/alerts-common-schema), [Service Health alerts](https://learn.microsoft.com/de-de/azure/service-health/alerts-activity-log-service-notifications-portal), [Resource Health alerts](https://learn.microsoft.com/de-de/azure/service-health/resource-health-alert-monitor-guide) |
| Power Automate | [E-mail triggers](https://learn.microsoft.com/de-de/power-automate/email-triggers), [HTTP action](https://learn.microsoft.com/de-de/azure/connectors/connectors-native-http) |
| NinjaOne | [Notification channels](https://www.ninjaone.com/docs/getting-started/alerting-and-notifications/endpoint-notification-channels-alerts/), [API webhook](https://app.ninjaone.com/apidocs-beta/core-resources/operations/configureWebhook) |
| Atera | [Using the Atera API](https://support.atera.com/hc/en-us/articles/219083397-Using-the-Atera-API) |
| Datto RMM | [Monitor webhooks](https://rmm.datto.com/help/en/Content/3NEWUI/Monitors/Webhooks.htm) |
| N-able N-central | [User notification methods](https://documentation.n-able.com/N-central/userguide/Content/User_Management/Role%20Based%20Permissions/user_notification_methods.htm), [XML notifications schema](https://developer.n-able.com/n-central/docs/xml-notifications-schema) |
| Tactical RMM | [Web hooks](https://docs.tacticalrmm.com/functions/webhooks/), [Alerting](https://docs.tacticalrmm.com/functions/alerting/) |
| Kaseya VSA 9, N-sight | [Kaseya VSA 9: alerts](https://help.vsa9.kaseya.com/help/Content/VSA/4239.htm), [N-sight: server alerts](https://documentation.n-able.com/remote-management/userguide/Content/selectemailsforspecificchecksorwhereaserverisoverdue.htm), [N-sight: mail templates](https://documentation.n-able.com/remote-management/userguide/Content/setupthemailtemplates.htm) |
| Zammad | [Add webhooks](https://admin-docs.zammad.org/de/latest/manage/webhook/add.html), [Trigger](https://admin-docs.zammad.org/de/latest/manage/trigger.html) |
| GLPI | [Webhook](https://help.glpi-project.org/documentation/modules/configuration/webhook) |
| Znuny / OTRS | [Znuny: Generic Agent](https://doc.znuny.org/znuny/admin/automation/generic_agent/index.html), [OTRS: Generic Agent](https://academy.otrs.com/doc/admin/processes-automation/generic-agent/) |
| Jira Service Management | [Send web request](https://support.atlassian.com/cloud-automation/docs/jira-automation-actions/#Send-web-request) |
| ServiceNow | [Business rules](https://www.servicenow.com/docs/r/zurich/api-reference/business-rules-classic/c_BusinessRules.html) |
| TOPdesk | [Creating actions](https://docs.topdesk.com/en/creating-actions.html), [Action sequences](https://docs.topdesk.com/en/composing-your-action-sequence.html) |
| curl | [curl man page](https://curl.se/docs/manpage.html), [HTTP POST with curl](https://everything.curl.dev/http/post/index.html) |

Stand der Links: 08.12.2026. Lücken: Uptime Kuma hat keine eigene Seite zum Webhook (der Link zeigt auf den Quellcode).
Die Doku von ConnectWise und die API-Referenz von Atera liegen hinter einem Login. Atera schaltet alte API-Keys am
26.01.2027 ab; Details in der Atera-Anleitung.

## So funktioniert es

```text
 Monitoring ──POST──► /api/hooks/<token> ──► Ereignis (Schlüssel, Problem/Erholung, Host, Service, Titel, Text, Dringlichkeit)
                                                   │
        Problem ──► für diesen Schlüssel schon offen? ── ja ──► „duplicate“ (nichts ändert sich)
           │ nein
           ├─ eine Regel passt ──────────► Meldung mit den Worten der Regel        „created“
           └─ keine Regel: die Quelle ──► Zur Freigabe vorhalten                  „draft“
                                          Unverändert veröffentlichen             „created“
                                          Ignorieren                              „ignored“
        Erholung ─► offene Meldung zu diesem Schlüssel? ─► veröffentlicht: Behoben       „resolved“
                                                            Entwurf oder in der Wartezeit: still gelöscht  „cancelled“
                                                            keine: nichts             „ignored“
```

- **Eine Quelle pro Monitoring-System** (oder pro Instanz). Schlüssel werden nur innerhalb einer Quelle
  verglichen.
- **Eine Regel gilt für alle Quellen oder für genau eine** (ab 0.14). Probiert wird von oben nach unten; die erste
  passende gewinnt.
- **Wartezeit**: Eine veröffentlichte Meldung erscheint erst nach dieser Zeit. Kommt die Erholung vorher, wird sie
  gelöscht und niemand hat sie gesehen.
- **Empfänger**: Die Empfänger der Regel gewinnen; ohne Regel gelten die Empfänger der Quelle. Leer
  = alle.

## Quelle verbinden

Unter **Monitoring** steht jede Quelle mit ihrem letzten Eingang und dem, was ohne passende Regel passiert. **Quelle
verbinden** führt durch drei Schritte:

1. **Was verbindest du?** Das **System** hilft beim Namen und führt zur Anleitung; gespeichert wird es nicht. Der **Name**,
   z. B. `Zabbix`, erscheint in der Historie als Herkunft.
2. **Adresse eintragen**: Nach **Anlegen** zeigt Notiflag die Webhook-URL und einen fertigen `curl`-Testbefehl:
   `https://status.example.com/api/hooks/sb_0123456789abcdef…`. **Jetzt kopieren** – gespeichert wird nur ein Hash des
   Tokens. Verloren? [Neue Adresse erzeugen](#neue-adresse). Sobald der erste Eingang da ist, steht das hier.
3. **Was, wenn keine Regel passt?**
   - **Alarme ohne passende Regel**: am Anfang **Zur Freigabe vorhalten**. Solche Alarme warten unter
     *Meldungen → Braucht dich*, bis jemand *Veröffentlichen* oder *Verwerfen* klickt.
   - **Empfänger**: wer Alarme ohne passende Regel bekommt; leer für alle.
   - **Wartezeit vor der Anzeige (Sekunden)**: gilt auch mit Regel. `60` ist ein guter Wert gegen kurze Aussetzer, `0` zum
     Testen.

Name, Verhalten, Empfänger und Wartezeit änderst du später mit **Verbindung** an der Quelle. Die Änderung gilt für neue Alarme. Die
Quelle für Microsoft 365 wird über ihren Namen gefunden: Beim Umbenennen auch `M365_INTEGRATION` anpassen. **Löschen**
steht ebenfalls dort: Alarme der Quelle werden dann abgelehnt, ihre offenen Meldungen beendest du von Hand.
Regeln nur für diese Quelle [bleiben stehen, greifen aber nicht mehr](#regeln-für-eine-quelle).

An der Quelle steht ab 0.14, wie viele Regeln nur für sie und wie viele für alle Quellen gelten. **Regeln** öffnet die
[Regeln](#regeln), gefiltert auf diese beiden. **Neue Regel** wählt dann die Quelle und einen Ordner mit ihrem Namen vor.

Behandle die URL wie ein Passwort: Wer sie hat, kann Meldungen auf alle Bildschirme bringen. *Letzter Eingang* ist der
schnellste Weg zu sehen, ob überhaupt etwas ankommt.

### Neue Adresse

Ab 0.14. Ist die Adresse verloren oder bekannt geworden, erzeugst du unter **Verbindung → Neue Adresse erzeugen** eine neue.
Die alte gilt sofort nicht mehr: Bis du die neue im Monitoring-System einträgst, kommen keine Alarme an. Regeln und
Einstellungen bleiben. Microsoft 365 fragt der Server selbst ab, dort fehlt der Knopf.

### Quellen exportieren und importieren

Ab 0.14, unter **Monitoring → Import und Export**. Die Datei enthält Name, Verhalten ohne Regel, Wartezeit und Empfänger,
aber **nie die Adresse**, auch keinen Hash davon.

- Vor dem Speichern zeigt eine Vorschau, was neu ist, was sich ändert und wo es Probleme gibt. Bei einem Problem, z. B. einer
  unbekannten Benachrichtigungsgruppe, wird nichts gespeichert.
- Quellen mit gleichem Namen: **Überspringen** oder **Einstellungen übernehmen**; ihre alte Adresse bleibt gültig.
- Jede neue Quelle bekommt eine neue Adresse. Alle stehen einmal zusammen da, mit **Kopieren**.

Importiere die Quellen vor den [Regeln](regeln-import-export.md): Eine Regel für eine Quelle findet sie über den Namen.

```json
{"format":"notiflag-sources","version":1,"sources":[
  {"name":"Zabbix","unmatched":"draft","delay_seconds":60,"targets":["team:IT"]}]}
```

`unmatched` ist `draft`, `publish` oder `ignore`. `targets` ist bei neuen Quellen Pflicht; eine leere Liste bedeutet alle.

## Problem und Erholung

Notiflag reagiert nur auf Probleme und Erholungen. Bestätigungen, Wartungsfenster, Flattern, Kommentare und
Testnachrichten ohne Zustand werden ignoriert.

| Wert (Groß-/Kleinschreibung egal) | Bedeutung |
|---|---|
| `problem` `down` `critical` `crit` `warning` `warn` `unknown` `unreachable` `firing` `error` `fail` `failed` `failure` `alerting` `1` | **Problem**: Meldung öffnen |
| `ok` `up` `resolved` `recovery` `recovered` `resolve` `normal` `0` | **Erholung**: Meldung als behoben beenden |
| alles andere (`ACKNOWLEDGEMENT`, `pending`, …) | ignoriert |

**Dringlichkeit** – bestimmt die Farbe:

| Notiflag | Wörter, die darauf abgebildet werden |
|---|---|
| Störung | `error` `critical` `crit` `highest` `high` `disaster` `major` `page` `down` `unreachable` `unknown` |
| Einschränkung | `warning` `warn` `average` `minor` `moderate` `medium` `degraded` |
| Hinweis | `info` `information` `informational` `not classified` `none` `notice` `low` `lowest` |

Ohne Angabe wird ein `warning`-Zustand zur Einschränkung, jedes andere Problem zur Störung. Eine Regel kann die
Dringlichkeit überschreiben.

## Der Schlüssel

Jedes Ereignis hat einen **Schlüssel**. Die Erholung muss denselben Schlüssel tragen wie das Problem, sonst bleibt
die Meldung stehen. Die Anleitungen setzen ihn passend (z. B. `zabbix-<Event-ID>`, `host/service` bei Checkmk und
Nagios, den Fingerprint bei Alertmanager und Grafana).

Solange zu einem Schlüssel eine Meldung offen ist (veröffentlicht, in der Wartezeit oder wartend auf Freigabe),
werden weitere Probleme mit `duplicate` beantwortet – Wiederholungen, Eskalationen und der Wechsel von *Warning*
zu *Critical* erzeugen keine zweite Meldung. Nach Beheben oder Verwerfen ist der Schlüssel wieder frei.

## Regeln

Anwender sollen „E-Mail ist gestört. Wir arbeiten daran.“ lesen, nicht `SMTP CRITICAL - connect to port 25 failed`.
Dafür gibt es Regeln. **Regeln → Monitoring → Neue Regel**. Links steht die Liste, rechts die
gewählte Regel, von links nach rechts zu lesen: *Wenn das hereinkommt* → *Zeige das* → *Bei diesen Leuten*.

| Feld | Bedeutung |
|---|---|
| **Name der Regel** | Optional, ab 0.14. Steht in der Liste; ohne Namen steht dort der Titel. Namen dürfen doppelt vorkommen |
| **Quelle** | Ab 0.14: **Alle Quellen** oder genau eine, siehe [Regeln für eine Quelle](#regeln-für-eine-quelle) |
| **Host/Dienst** | Muster mit `*` (beliebiger Text) und `?` (ein Zeichen), Groß-/Kleinschreibung egal. Verglichen mit `host/service`, dem Schlüssel und dem Titel; eins davon muss passen. Das Muster muss den **ganzen** Text treffen: `mail01` passt nicht auf `mail01/SMTP`, `mail01/*` schon. `*` überspringt auch `/` |
| **Titel** / **Nachricht** | Was Anwender lesen. Variablen: `{host}` `{service}` `{title}` `{message}` |
| **Dringlichkeit** | *Wie gemeldet* übernimmt die Dringlichkeit des Alarms |
| **Empfänger** | Wer es sieht. Eine neue Regel hat noch keine: Wähle Empfänger oder bewusst **Alle**, sonst lässt sie sich nicht speichern |
| **Ordner** | Optional, sortiert nur die Liste, siehe [Ordner](regeln-import-export.md#ordner) |
| **Schlagwörter** | Optional, um Regeln wiederzufinden: Liste mit `tag:schlagwort` filtern |
| **Aktiv** | Ausgeschaltet bleibt die Regel stehen, greift aber nicht |

Regeln werden von oben nach unten probiert: Die erste passende gewinnt. Die Reihenfolge
änderst du mit **↑ Hoch** und **↓ Runter** an der gewählten Regel. Zum Ändern klickst du eine Regel an und speicherst
unten; mit ungespeicherten Änderungen fragt Notiflag nach, bevor es zur nächsten Regel geht. Für alles, was auf keine
Regel passt, gilt die Einstellung der Quelle (letzte Zeile der Liste, **Alles andere**). Ab 0.11.0 sind bis zu 5000 Regeln möglich, und sie lassen sich
[als JSON exportieren und importieren](regeln-import-export.md), etwa mit einem KI-Assistenten vorbereitet. Eine Regel
hinter einem weiter gefassten Muster ist mit [*Greift nie*](regeln-import-export.md#regeln-die-nie-greifen) markiert.

Eine Meldung aus einer Regel wird **ohne Freigabe** veröffentlicht (nach der Wartezeit). Die übliche Einrichtung:
Regeln für die Alarme, über die du nachgedacht hast, *Zur Freigabe vorhalten* für alles andere.

Unter dem Muster steht, auf wie viele der letzten Ereignisse im [Eingangsprotokoll](#eingangsprotokoll) die Regel
gepasst hätte und wie viele davon schon eine Regel weiter oben abfängt. Verglichen wird mit bis zu 1000 Problemen,
genau so, wie Notiflag im Ernstfall entscheidet. Bei einer Regel für eine Quelle zählen nur deren Ereignisse.

### Regeln für eine Quelle

Ab 0.14 gilt eine Regel für **Alle Quellen** oder für genau eine. Regeln von vor dem Update gelten weiter für alle.

- **Quelle** über der Liste zeigt, was für eine Quelle greifen kann: ihre eigenen Regeln und die für alle Quellen.
- Quelle und Ordner sind getrennt: Die Quelle bestimmt, für wen die Regel gilt. Der Ordner sortiert nur.
- **Löschst du eine Quelle**, bleiben ihre eigenen Regeln stehen, sind mit *Quelle fehlt* markiert und greifen nicht. Sie
  gelten nie von selbst für alle Quellen. Wähle an der Regel eine andere Quelle, dann greift sie wieder.

Gehst du auf eine Version vor 0.14 zurück, kennt sie die Quelle nicht: Dort gelten alle Regeln für alle Quellen.

### Regel daraus machen

Ab 0.12. Aus einem Eintrag im Eingangsprotokoll oder aus einer Meldung, die zur Freigabe wartet, wird mit
**Regel daraus machen** eine Regel. Das Formular ist dann vorausgefüllt: Quelle, Muster, Titel und Dringlichkeit aus dem Alarm,
als Nachricht `{message}`. Für das Muster wählst du:

| Auswahl | Muster | passt auf |
|---|---|---|
| genau diesen Dienst auf diesem Host | `mail01/SMTP` | nur diesen Alarm |
| alle Dienste dieses Hosts | `mail01/*` | alles von `mail01` |
| diesen Dienst auf allen Hosts | `*/SMTP` | SMTP auf jedem Host |
| Ereignisse mit diesem Titel | `SMTP antwortet nicht` | jeden Alarm mit diesem Titel, egal von welchem Host |

Bei den beiden weiter gefassten Mustern schlägt Notiflag `{title}` als Titel vor, damit jeder Alarm seinen eigenen
Titel behält. Einen Titel, den du selbst geschrieben hast, ändert die Auswahl nicht mehr. Gespeichert wird erst, wenn
du Empfänger gewählt hast und **Anlegen** klickst; neue Regeln kommen ans Ende der Liste. Hat ein Alarm weder Host noch Dienst, gibt es nur die
Auswahl nach dem Titel; fehlt auch der Titel, wird der Schlüssel zum Muster.

### Welche Regel greift?

Ab 0.12. Unter der gewählten Regel gibst du Quelle, Host und Dienst ein, bei Bedarf auch Titel, Nachricht und
Dringlichkeit, und klickst **Prüfen**. Notiflag zeigt, welche Regel greifen würde (oder was die Quelle ohne passende Regel tut), wer die
Meldung bekäme, wie die Leiste mit ersetzten Platzhaltern aussähe, die Wartezeit und die Schritte der Entscheidung.
Mit **Welche Regel greift?** an einem Eintrag im [Eingangsprotokoll](#eingangsprotokoll) übernimmst du ein Ereignis so,
wie es angekommen ist, samt seiner Quelle.

Es wird nichts gespeichert und nichts gesendet. Der Probelauf nutzt dieselbe Auswertung wie ein echter Alarm. Ist zu dem
Alarm gerade eine Meldung offen, steht das zuerst da: Ein echter Alarm zählte dann nur als Wiederholung. Was die
Regeln entscheiden, gilt erst, sobald die Meldung behoben ist.

Beispiele:

| Muster | Titel | Nachricht | passt auf |
|---|---|---|---|
| `mail*/*` | E-Mail ist gestört | Senden und Empfangen kann gerade nicht funktionieren. Wir arbeiten daran. | jeden Alarm der Hosts `mail…` |
| `*/SMTP*` | E-Mail ist gestört | Ausgehende E-Mails verzögern sich. | den Dienst SMTP auf jedem Host |
| `erp-db?/*` | Das ERP-System ist nicht verfügbar | Bitte speichert eure Arbeit. Wir melden uns, wenn es wieder geht. | `erp-db1/…` bis `erp-db9/…` |
| `*vpn*` | VPN-Verbindungen fallen aus | Arbeiten von zu Hause geht gerade nicht. | alles mit „vpn“ in Host, Service, Schlüssel oder Titel |

## Ticketsysteme: bekannte Störungen für alle

Monitoring meldet, was es erkennt. Ein Ticketsystem deckt den Rest ab: Weiß die IT von einer Störung – gemeldet von
Anwendern, einem Lieferanten, gefunden von einem Techniker –, bringt das Ticket die Meldung auf alle Bildschirme.
Anwender sehen „Die IT ist dran“ und eröffnen keine zwanzig weiteren Tickets. Ist das Ticket gelöst, wird die
Meldung beendet.

- **Nur markierte Tickets**: ein Tag, eine Kategorie, eine Queue, die höchste Priorität oder das Major-Incident-Merkmal
  des Systems.
- **Ticketnummer = Schlüssel.** Öffnen oder Markieren sendet ein Problem, Lösen/Schließen die Erholung.
- **Zur Freigabe vorhalten** ist empfohlen: Tickettitel sind für die IT geschrieben, nicht für Anwender.

Anleitungen für Zammad, GLPI, Znuny/OTRS, Jira Service Management, ServiceNow und TOPdesk stehen in der Tabelle
oben. Andere Systeme (helpLine, Freshservice, HaloPSA, Autotask, …): ein ausgehender Webhook, ein HTTP-Schritt in
Automatisierungen oder eine Skript-Aktion sendet das allgemeine Format mit `"key": "<system>-<ticketnummer>"`.

## Allgemeines Format

Für Systeme ohne eigene Anleitung: `POST` an die Webhook-URL, ein JSON-Objekt (oder eine Liste von bis zu 200).
Der `Content-Type` wird nicht geprüft; flaches XML wird ebenfalls angenommen (für N-able N-central).

```json
{
  "status":   "problem",
  "host":     "mail01",
  "service":  "SMTP",
  "message":  "Port 25 antwortet nicht",
  "severity": "error",
  "key":      "optional-stabile-id",
  "title":    "optional, Standard: \"SMTP (mail01)\""
}
```

| Feld | Auch akzeptiert | Hinweise |
|---|---|---|
| `status` | `state`, `type` | Pflicht, siehe [Problem und Erholung](#problem-und-erholung) |
| `host` | `hostname`, `instance` | Eins von host, service, key, title ist Pflicht |
| `service` | `check`, `trigger` | |
| `key` | `id`, `event_id` | Empfohlen; Standard `host/service` |
| `title` | `summary`, `subject`, `name` | Standard `service (host)`; höchstens 120 Zeichen |
| `message` | `description`, `output`, `text`, `msg` | Höchstens 1500 Zeichen |
| `severity` | `priority` | siehe Dringlichkeit |

Antwort: `{"ok": true, "events": ["created"]}` – pro erkanntem Ereignis eines von `created`, `draft`, `duplicate`,
`resolved`, `cancelled`, `ignored`. Eine leere Liste heißt: kein Problem und keine Erholung erkannt.

**Anmeldung** – drei gleichwertige Wege:

| Weg | Aufruf | Wann |
|---|---|---|
| Token im Pfad | `POST /api/hooks/<token>` | alles, was nur eine URL kennt |
| Bearer-Header | `POST /api/hooks` mit `Authorization: Bearer <token>` | hält den Token aus URLs und Logs |
| Abfrageparameter | `POST /api/hooks?token=<token>` | Werkzeuge, die weder Pfad noch Header ändern können |

## Eingangsprotokoll

Ab 0.12. Unter **Monitoring → Eingangsprotokoll** siehst du, was die Quellen gesendet haben und
was daraus wurde. Neue Einträge erscheinen nach wenigen Sekunden, ohne dass du die Seite neu lädst. Das ist vor allem
nützlich, wenn ein Alarm ohne passende Regel verworfen wurde: Solche Einträge sind rot markiert.

Die Tabelle zeigt Zeit, Quelle, Alarm, was Notiflag getan hat, und die Regel. Ein Klick auf die Regel öffnet sie, **Regel
anlegen** macht aus dem Alarm eine. Klickst du den Alarm an, siehst du,
wie entschieden wurde (welche Regel passte oder dass keine passte, welche Einstellung der Quelle galt, die
Wartezeit) und die empfangenen Daten. Mit **Regel … zeigen** springst du zur Regel, mit
[**Regel daraus machen**](#regel-daraus-machen) legst du eine an, mit
[**Welche Regel greift?**](#welche-regel-greift) probierst du das Ereignis gegen die aktuellen Regeln aus.

| Ergebnis | Bedeutung |
|---|---|
| Regel hat gegriffen, veröffentlicht | Die erste passende Regel bestimmt Text, Dringlichkeit und Empfänger |
| Keine Regel, unverändert veröffentlicht | Einstellung *Unverändert veröffentlichen* |
| Keine Regel, zur Freigabe vorgehalten | Einstellung *Zur Freigabe vorhalten*: Die Meldung wartet unter **Meldungen** |
| Keine Regel, verworfen | Einstellung *Ignorieren*: Es wurde nichts angezeigt |
| Erholt, bevor es angezeigt wurde | Die Erholung kam in der Wartezeit oder vor der Freigabe |
| Wiederholung einer offenen Meldung | Zu diesem Schlüssel ist schon eine Meldung offen |
| Wieder in Ordnung, Meldung behoben | Die Erholung hat die offene Meldung beendet |
| Wieder in Ordnung, keine offene Meldung | Es war nichts offen, was hätte enden können |
| Abgelehnt | Token ungültig oder Daten nicht lesbar |
| Nichts erkannt | Lesbare Daten ohne Problem oder Erholung, z. B. eine Bestätigung |

Filtern kannst du nach Quelle, Ergebnis und Text; **Nur verworfene** zeigt die verworfenen Alarme.
**Anhalten** friert die Liste ein, zum Beispiel, während du einen Eintrag liest. Kommt dasselbe innerhalb einer
Minute noch einmal, zählt der Eintrag mit („3-mal“), statt eine neue Zeile anzulegen. So bleiben auch viele ungültige
Anfragen von außen eine Zeile.

**Datenschutz:** Empfangene Daten können Namen und andere personenbezogene Angaben enthalten. Deshalb:

- Einträge werden nach 7 Tagen gelöscht, und es gibt höchstens 5000. Beides stellst du unter **Aufbewahrung** ein;
  mit 0 Tagen protokolliert Notiflag nichts mehr und löscht nach einer Rückfrage alle Einträge. **Protokoll leeren** löscht alle Einträge sofort.
- Tokens, Passwörter, `Authorization`-Angaben und ähnliche Felder werden vor dem Speichern entfernt; Kopfzeilen der
  Anfrage werden nie gespeichert.
- **Monitoring → Import und Export → Als CSV exportieren** (ab 0.14) speichert alle Einträge, die zu den gesetzten Filtern
  passen, als Tabelle für Excel, ohne die empfangenen Rohdaten. Ein Apostroph vor einem Wert verhindert, dass Excel ihn als
  Formel ausführt. Die Datei kann personenbezogene Daten enthalten und wird nicht von selbst gelöscht.
- Nur Administratoren sehen das Protokoll. Es wird nicht an den Hub eines Dienstleisters übertragen.
- Schlägt das Protokollieren fehl, wird der Alarm trotzdem verarbeitet.

## Fehlersuche

Zuerst ins [Eingangsprotokoll](#eingangsprotokoll) schauen: Dort steht, ob etwas ankam und was damit passiert ist.

Am schnellsten von außen: ein Aufruf von Hand direkt vom Monitoring-Server – das prüft Netz, TLS, Token und Einstellung auf
einmal:

```bash
curl -sS -X POST 'https://status.example.com/api/hooks/<token>' -H 'Content-Type: application/json' \
  -d '{"status":"problem","host":"notiflag-test","service":"manuell"}'
curl -sS -X POST 'https://status.example.com/api/hooks/<token>' -H 'Content-Type: application/json' \
  -d '{"status":"ok","host":"notiflag-test","service":"manuell"}'
```

| Symptom | Ursache und Lösung |
|---|---|
| `401 Unknown integration token` | Token unvollständig kopiert oder Quelle gelöscht |
| `400 JSON body required` | Das Werkzeug sendet Formulardaten oder setzt Text mit Anführungszeichen ungeschützt in eine JSON-Vorlage |
| `SSL certificate problem` | Der Monitoring-Server vertraut deinem Zertifikat nicht – Root-CA dort installieren, Prüfung nicht abschalten |
| `{"ok":true,"events":[]}` | Weder Problem noch Erholung – Test-Knopf, Bestätigung, `pending` oder ein unbekanntes Zustandswort |
| `draft`, aber nichts zu sehen | So gewollt: *Zur Freigabe vorhalten*. Freigeben oder eine Regel anlegen |
| `created`, aber noch nichts zu sehen | Die Wartezeit läuft |
| Meldung verschwindet nicht | Die Erholung kam nie an (im Monitoring abgeschaltet) oder mit anderem Schlüssel |
| `ignored` bei einer Erholung | Keine offene Meldung zu diesem Schlüssel: schon behoben, verworfen oder an eine andere Quelle geschickt |
| Verworfener Alarm kommt wieder | Das Monitoring wiederholt Benachrichtigungen; nach *Verwerfen* ist der Schlüssel frei. An der Quelle stoppen |
| Regel passt nicht | Muster müssen den ganzen Text treffen: `mail01/*` statt `mail01`, `*/SMTP` statt `SMTP` |

Das Server-Log hat pro Ereignis eine Zeile mit Quelle, Schlüssel, Problem/Erholung und Ergebnis:

```bash
docker compose logs --since 1h notiflag | grep "monitoring event"
```

Ausführliche Referenz auf Englisch: [docs/INTEGRATIONS.md](https://github.com/GerryCrooked/notiflag/blob/main/docs/INTEGRATIONS.md).
