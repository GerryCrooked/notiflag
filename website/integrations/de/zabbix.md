---
id: zabbix
title: Zabbix
seo_title: Zabbix-Alarme auf jedem Windows-Desktop | Notiflag
description: Zabbix-Probleme automatisch allen Anwendern zeigen – als Leiste auf jedem Windows-PC, mit Entwarnung bei Recovery. Medientyp importieren, fertig.
lang: de
slug: zabbix
order: 2
---

# Zabbix-Alarme auf jedem Windows-Desktop

Wenn in Zabbix ein Trigger auslöst, weißt du Bescheid – deine Anwender nicht. Mit Notiflag wird ein
Zabbix-Problem zu einer Leiste am Rand jedes Windows-Desktops: „E-Mail ist gestört. Wir arbeiten daran.“ Löst
sich das Problem (oder schließt du es von Hand), wird die Leiste grün und verschwindet.

## Was du bekommst

- **Weniger Anrufe bei Störungen.** Die Anwender wissen Bescheid, bevor sie zum Telefon greifen.
- **Klartext statt Trigger-Namen.** Regeln übersetzen `mail01/SMTP service is down` in einen Satz, den jeder
  versteht. Alarme ohne Regel warten auf deine Freigabe.
- **Automatische Entwarnung.** Das Recovery-Event von Zabbix entwarnt die Meldung, du musst nichts nachschieben.
- **Gezielt.** An alle, an Computer nach Namensmuster oder an AD-Gruppen und OUs.
- **Selbst gehostet.** Zabbix spricht nur mit deinem Notiflag-Server, nichts geht in eine Cloud.

## Einrichtung in drei Schritten

1. **Integration in Notiflag anlegen.** *Einstellungen → Monitoring → Integration hinzufügen*, Name `Zabbix`,
   *Zur Freigabe vorhalten*, Wartezeit `60` Sekunden. Die Webhook-URL kopieren.
2. **Medientyp importieren.** Ab Zabbix 7.0: *Alerts → Media types → Import* mit `media_notiflag.yaml`. Für
   Zabbix 6.0 bis 6.4 liegt das Skript einzeln bei.
3. **Benutzer und Aktion.** Ein Benutzer `notiflag` mit Leserechten auf die relevanten Hostgruppen bekommt die
   Webhook-URL als Medium. Eine Trigger-Aktion schickt Probleme **und Recovery** an diesen Benutzer – etwa für
   alle Trigger mit dem Tag `audience: users`.

Die vollständige Anleitung mit allen Parametern und Tests:
[Zabbix-Anleitung auf GitHub](https://github.com/GerryCrooked/notiflag/blob/main/integrations/zabbix/README.md)
(Englisch). Getestet mit Zabbix 7.0: Trigger, Aktion, Medientyp, Problem und Recovery.

## Wie Zabbix auf Notiflag abgebildet wird

| Zabbix | Notiflag |
|---|---|
| Problem-Event | Meldung öffnen |
| Recovery oder manuell geschlossen | Entwarnung |
| Bestätigen, Kommentar, Schweregrad ändern | ignoriert |
| *Not classified*, *Information* | Hinweis (blau) |
| *Warning*, *Average* | Einschränkung (gelb) |
| *High*, *Disaster* | Störung (rot) |

Problem und Recovery werden über die Event-ID zusammengeführt (`zabbix-<Event-ID>`), deshalb entwarnt die
richtige Recovery immer die richtige Meldung.

## Beispiel-Regel

| Muster | Titel | Nachricht |
|---|---|---|
| `mail*/*` | E-Mail ist gestört | Senden und Empfangen kann gerade nicht funktionieren. Wir arbeiten daran. |

Mehr zu Regeln, Wartezeit und Empfängern: [Monitoring anbinden](/doku/monitoring/#regeln).

## Häufige Fragen

### Welche Zabbix-Versionen werden unterstützt?

Zabbix 6.0 und neuer. Ab 7.0 importierst du den fertigen Medientyp, für 6.0 bis 6.4 legst du ihn mit dem
beiliegenden Skript an.

### Brauche ich einen Zabbix-Agenten auf den Arbeitsplätzen?

Nein. Zabbix schickt den Alarm per Webhook an den Notiflag-Server, die Arbeitsplätze holen ihn dort ab. Auf den PCs
läuft nur der Notiflag-Client.

### Was passiert, wenn ein Trigger flattert?

Mit der Wartezeit (zum Beispiel 60 Sekunden) erscheint die Meldung erst, wenn das Problem so lange besteht. Kommt die
Recovery vorher, wird die Meldung still gelöscht und niemand sieht sie.

### Was kostet das?

Bis 10 PCs kostenlos, mit allen Funktionen. Ab 11 PCs mit Lizenz – siehe [Preise](/#preise).

## Loslegen

[Server in 15 Minuten starten](/doku/schnellstart/) · [Alle Integrationen](/integrationen/)
