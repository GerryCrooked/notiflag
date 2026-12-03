---
id: checkmk
title: Checkmk
seo_title: Checkmk-Alarme auf jedem Windows-Desktop | Notiflag
description: Checkmk-Alarme (CRIT, DOWN) automatisch allen Anwendern zeigen – als Leiste auf jedem Windows-PC, mit Entwarnung bei OK. Ein Skript, eine Regel.
lang: de
slug: checkmk
order: 3
---

# Checkmk-Alarme auf jedem Windows-Desktop

Geht in Checkmk ein Service auf CRIT oder ein Host auf DOWN, erfahren es mit Notiflag auch die Anwender – als
schmale Leiste am Rand jedes Windows-Desktops, in ihren Worten: „Das Intranet ist nicht erreichbar. Wir arbeiten
daran.“ Ist alles wieder OK, wird die Leiste grün und verschwindet.

## Was du bekommst

- **Weniger Anrufe bei Störungen.** Die Anwender wissen Bescheid, bevor sie zum Telefon greifen.
- **Klartext statt Plugin-Output.** Regeln übersetzen `intranet01/HTTPS CRIT` in einen verständlichen Satz.
  Alarme ohne Regel warten auf deine Freigabe.
- **Automatische Entwarnung.** Die Checkmk-Recovery entwarnt die Meldung.
- **Gezielt.** An alle, an Computer nach Namensmuster oder an AD-Gruppen und OUs.
- **Alle Editionen.** Checkmk 2.0 und neuer, Raw, Enterprise und Cloud – das Skript ist reines Python 3 ohne
  zusätzliche Module.

## Einrichtung in drei Schritten

1. **Integration in Notiflag anlegen.** *Einstellungen → Monitoring → Integration hinzufügen*, Name `Checkmk`,
   *Zur Freigabe vorhalten*, Wartezeit `60` Sekunden. Die Webhook-URL kopieren.
2. **Skript installieren.** Als Site-Benutzer nach `~/local/share/check_mk/notifications/notiflag` kopieren und
   ausführbar machen. Ein Neustart ist nicht nötig.
3. **Benachrichtigungsregel.** *Setup → Events → Notifications → Add notification rule*: Host *Up ↔ Down*, Service
   *Any → Critical* und *Any → OK*, gefiltert auf das, was Anwender betrifft (zum Beispiel Host-Label
   `audience:users`). Methode **Notiflag**, Parameter 1 ist die Webhook-URL.

Die vollständige Anleitung mit Tests von der Kommandozeile:
[Checkmk-Anleitung auf GitHub](https://github.com/GerryCrooked/notiflag/blob/main/integrations/checkmk/README.md)
(Englisch). Getestet mit Checkmk 2.4 Raw: Host- und Service-Probleme, Recovery, übersprungene Bestätigungen.

## Wie Checkmk auf Notiflag abgebildet wird

| Checkmk | Notiflag |
|---|---|
| `PROBLEM` | Meldung öffnen |
| `RECOVERY` | Entwarnung |
| Acknowledgement, Downtime, Flapping | ignoriert |
| Service `WARNING` | Einschränkung (gelb) |
| Service `CRITICAL`, `UNKNOWN`, Host `DOWN`, `UNREACHABLE` | Störung (rot) |

Der Schlüssel ist `host/service`. Ein Wechsel von WARN auf CRIT erzeugt keine zweite Meldung.

## Häufige Fragen

### Funktioniert das mit der Checkmk Raw Edition?

Ja. Das Skript nutzt die normale Benachrichtigungsschnittstelle, die es in allen Editionen ab 2.0 gibt.

### Was ist bei verteilten Setups?

Das Skript muss auf jeder Site liegen, die Benachrichtigungen verschickt.

### Bekommen die Anwender auch Warnungen?

Nur wenn du *Any → Warning* in die Regel aufnimmst. Viele zeigen Anwendern nur CRIT und DOWN.

### Was kostet das?

Bis 10 PCs kostenlos, mit allen Funktionen. Ab 11 PCs mit Lizenz – siehe [Preise](/#preise).

## Loslegen

[Server in 15 Minuten starten](/doku/schnellstart/) · [Alle Integrationen](/integrationen/)
