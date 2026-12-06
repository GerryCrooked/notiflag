---
id: prtg
title: PRTG
seo_title: PRTG-Benachrichtigungen auf jedem Windows-Desktop | Notiflag
description: PRTG-Sensoren auf Down oder Warnung allen Anwendern zeigen – als Leiste auf jedem Windows-PC, mit Entwarnung bei Up. Per PowerShell oder HTTP-Aktion.
lang: de
slug: prtg
order: 4
---

# PRTG-Alarme auf jedem Windows-Desktop

Fällt in PRTG der Sensor für Mail, ERP oder VPN auf *Down*, zeigt Notiflag es allen Anwendern – als Leiste am Rand
jedes Windows-Desktops: „Das ERP-System ist nicht verfügbar. Bitte speichert eure Arbeit.“ Ist der Sensor wieder
*Up*, wird die Leiste grün und verschwindet.

## Was du bekommst

- **Weniger Anrufe bei Störungen.** Die Anwender wissen Bescheid, bevor sie zum Telefon greifen.
- **Klartext statt Sensor-Meldung.** Regeln übersetzen `SMTP (mail01.example.local)` in einen verständlichen Satz.
  Alarme ohne Regel warten auf deine Freigabe.
- **Automatische Entwarnung.** Die PRTG-Benachrichtigung „Bedingung aufgehoben“ entwarnt die Meldung.
- **Gezielt.** An alle, an Computer nach Namensmuster oder an AD-Gruppen und OUs.
- **Passt zu Windows-Umgebungen.** PRTG und Notiflag-Client laufen beide auf Windows, verteilt wird der Client per
  MSI über GPO oder Intune.

## Einrichtung in drei Schritten

1. **Integration in Notiflag anlegen.** *Einstellungen → Monitoring → Integration hinzufügen*, Name `PRTG`,
   *Zur Freigabe vorhalten*, Wartezeit `60` Sekunden. Die Webhook-URL kopieren.
2. **Skript auf den PRTG-Core-Server.** `notiflag.ps1` nach
   `C:\Program Files (x86)\PRTG Network Monitor\Notifications\EXE\` kopieren, die Webhook-URL in eine Datei legen,
   die nur Administratoren und der PRTG-Dienst lesen dürfen.
3. **Benachrichtigungsvorlage und Trigger.** Vorlage `Notiflag` mit *Programm ausführen* (`notiflag.ps1`). Auf den
   Sensoren, die Anwender bemerken (Mail, Intranet, ERP, VPN), einen Status-Trigger: *Down* für 60 Sekunden →
   Notiflag, **und bei Aufhebung der Bedingung → Notiflag**.

Kein Skript auf dem PRTG-Server möglich? Dann geht es auch mit der eingebauten *HTTP-Aktion* – mit weniger
Möglichkeiten, siehe Anleitung.

Die vollständige Anleitung:
[PRTG-Anleitung auf GitHub](https://github.com/GerryCrooked/notiflag/blob/main/integrations/prtg/README.md)
(Englisch). Getestet wurde das Skript mit PowerShell 7 gegen einen Notiflag-Server – mit allen PRTG-Zuständen,
Umlauten und Anführungszeichen in Sensor-Meldungen. PRTG selbst war nicht Teil des automatischen Tests.

## Wie PRTG auf Notiflag abgebildet wird

| PRTG-Status | Notiflag |
|---|---|
| Down, Down (teilweise) | Störung (rot) |
| Warnung, Ungewöhnlich | Einschränkung (gelb) |
| Up | Entwarnung |
| Down (bestätigt), Pausiert, Unbekannt | ignoriert |

Der Schlüssel ist die Sensor-ID (`prtg-<id>`). Wechselt ein Sensor von *Down* auf *Warnung*, bleibt die erste
Meldung stehen, bis er wieder *Up* ist.

## Häufige Fragen

### Muss PowerShell auf dem PRTG-Server freigegeben werden?

Wenn Skripte dort gesperrt sind, ja: einmalig `Set-ExecutionPolicy RemoteSigned`. Die Anleitung beschreibt, warum das
in der 64- und der 32-Bit-PowerShell nötig sein kann.

### Wo setze ich die Trigger am besten?

Auf die wenigen Sensoren, die Anwender wirklich bemerken, oder auf eine Gruppe mit genau diesen Geräten. Trigger
werden vererbt, ein Trigger auf der Root-Gruppe erzeugt zu viel Lärm.

### Geht das auch mit PRTG Hosted Monitor?

Dort kannst du in der Regel keine eigenen Skripte ablegen. Nutze die *HTTP-Aktion*; der Notiflag-Server muss dann aus dem
Internet erreichbar sein.

### Was kostet das?

Bis 10 PCs kostenlos, mit allen Funktionen. Ab 11 PCs mit Lizenz – siehe [Preise](/#preise).

## Loslegen

[Server in 15 Minuten starten](/doku/schnellstart/) · [Alle Integrationen](/integrationen/)
