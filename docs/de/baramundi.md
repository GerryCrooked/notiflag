---
id: baramundi
title: baramundi
seo_title: Notiflag und baramundi: Client verteilen, Meldungen anbinden
description: Den Notiflag-Client mit der baramundi Management Suite verteilen – und was sich aus baramundi als Meldung an Notiflag schicken lässt.
lang: de
slug: baramundi
order: 18
---

# baramundi

**Kurz gesagt:** Den Notiflag-Client mit der baramundi Management Suite (bMS) zu verteilen ist der naheliegende
Einsatz. Meldungen aus baramundi an Notiflag zu schicken geht nur über ein Skript, das baramundi regelmäßig abfragt. Einen
ausgehenden Webhook haben wir in den öffentlichen Unterlagen nicht gefunden.

> **Ungetestet, nur nach Hersteller-Doku.** Uns stand kein baramundi-System zur Verfügung. Die Befehle und Pfade des
> Notiflag-Clients stammen aus unserem Installer, die Aussagen über baramundi aus den [Quellen](#quellen) unten. Menünamen
> können je nach Version abweichen. Stand: 08.12.2026.

## Notiflag-Client mit der bMS verteilen

### 1. Paket holen

In Notiflag unter **Computer → Paket für diesen Server herunterladen**. Das ZIP enthält `Notiflag.msi`, `install.cmd`,
`uninstall.cmd` und `README.txt`. Adresse und Client-Token deines Servers sind in `install.cmd` schon eingetragen. Das
Paket gehört deshalb nur auf eine interne Freigabe.

Entpacke es in einen eigenen Ordner je Version auf der Freigabe, aus der die bMS installiert, zum Beispiel
`Notiflag\0.7.1\`.

### 2. Anwendung anlegen

Lege in der bMS eine Windows-Anwendung an und trage ein:

| Angabe | Wert |
|---|---|
| Name, Hersteller, Version | `Notiflag`, `Notiflag`, Version der MSI |
| Architektur | 64 Bit |
| Installation | `install.cmd` aus dem Versionsordner |
| oder direkt | `msiexec /i Notiflag.msi SERVERURL=https://status.example.com CLIENTTOKEN=<CLIENT_TOKEN> /qn /norestart` |
| Deinstallation | `uninstall.cmd` aus **demselben** Versionsordner |
| Kontext | Computer, mit Administratorrechten (lokales System); keine Benutzeranmeldung nötig |
| Erfolg | Rückgabewert `0`; `3010` heißt: erfolgreich, Neustart nötig |

### 3. Erkennung

Erkenne den Client an einem dieser Merkmale:

- **Datei:** `C:\Program Files\Notiflag\notiflag-client.exe` ist vorhanden.
- **Installierte Software:** Name `Notiflag` mit der erwarteten Version. Nimm diese Regel, wenn die bMS auch
  Updates erkennen soll.

Verwende **nicht** den ProductCode der MSI: Er ändert sich mit jedem Build. Auch die Dateiversion der EXE eignet sich
nicht, denn die EXE enthält keine Versionsangabe.

### 4. Job anlegen und testen

1. Job mit einem Schritt zur Installation der Anwendung anlegen.
2. Zuerst einem Test-PC zuweisen. Der Client startet nach der Installation in jeder angemeldeten Sitzung.
3. In Notiflag unter **Computer** prüfen, ob der PC erscheint, und ihm eine Testmeldung schicken.
4. Danach der gewünschten Gruppe zuweisen.

### 5. Aktualisieren und entfernen

- **Update:** Neues Paket in einen neuen Versionsordner legen, Anwendung in der neuen Version anlegen, Job zuweisen. Die
  MSI ersetzt ältere Versionen selbst und übernimmt Adresse und Token. Vorher deinstallieren ist nicht nötig.
- **Server oder Token ändern:** Installation mit den neuen Werten noch einmal ausführen. Eine Erkennungsregel darf den
  Job dabei nicht überspringen.
- **Entfernen:** `uninstall.cmd` braucht die MSI, mit der installiert wurde. Mit einer anderen Version meldet
  `msiexec` den Fehler `1605` (Produkt nicht installiert).

### Proactive Hub

Laut baramundi kann der Proactive Hub Pakete aus einem geprüften Katalog installieren und deinstallieren, für einzelne
Endgeräte oder die ganze Umgebung. Ob sich dort eine **eigene MSI** mit Parametern hochladen lässt, konnten wir nicht
belegen. Frag das vorher bei baramundi an; bis dahin ist die bMS, Intune oder eine
[Gruppenrichtlinie](windows-client.md#gruppenrichtlinie-gpo) der sichere Weg.

## Meldungen aus baramundi an Notiflag

### Was baramundi anbietet

| Frage | Antwort |
|---|---|
| Schickt der Proactive Hub Alarme per Webhook, E-Mail oder Teams? | Für Webhook und Teams fanden wir keinen Beleg. Eine Produktseite zum Vorgänger perform2work nennt E-Mails an ITSM-Systeme, aber weder Format noch Entwarnung. |
| Was kann die Proactive Connect API? | GraphQL-API mit OAuth 2.0 (Client Credentials). Die Anleitung zeigt Abfragen zu Firmen, Umgebungen und Endgeräten, darunter `insights` mit Auffälligkeitswert, Status und letzter Erkennung. Alarme nennt sie nicht. Höchstens 10 Ergebnisse je Seite bei Endgeräten; zu Rate-Limits steht dort nichts. Das vollständige Schema ist nur mit Zugangsdaten abrufbar. |
| Was meldet die bMS selbst? | Persönliche Benachrichtigungen per E-Mail, zum Beispiel zu Jobs (in den Release Notes 2026 R2 erwähnt). Einen Webhook enthalten die von baramundi veröffentlichten bConnect-Schemas (2025 R2 bis 2026 R2) nicht. |
| Was lässt sich über bConnect abfragen? | Job-Instanzen mit Zustand (`FinishedSuccessfully`, `FinishedWithError` …), Endgerät und Zeit der letzten Aktion; letzter Kontakt eines Windows-Endgeräts (`lastSeen`); ab 2026 R1 Regelverstöße und Schwachstellen. |

### Welcher Weg passt

| Weg | Bewertung |
|---|---|
| a) Webhook des Proactive Hub | Nicht möglich, solange baramundi keinen dokumentiert. |
| **b) Abfrage-Skript für bConnect** | **Empfohlen, wenn du Meldungen brauchst.** Nur für ausgewählte Jobs, die Anwender betreffen. Problem bei `FinishedWithError`, Entwarnung bei `FinishedSuccessfully` derselben Job-Instanz. Schlüssel `baramundi-<Job-Instanz-ID>`. |
| c) n8n-Workflow | Möglich mit dem n8n-Node von baramundi. Der Hersteller nennt ihn *Technical Preview* und rät vom produktiven Einsatz ab. |
| d) PowerShell-Schritt im Job | Nur ein Notbehelf: Der Schritt muss bei einem Fehler überhaupt noch laufen, und die Entwarnung musst du selbst senden. |

Ein fertiges Skript liefert Notiflag derzeit nicht mit. Wer es selbst baut, sendet das
[allgemeine Format](monitoring.md#allgemeines-format):

```json
{
  "status": "problem",
  "key": "baramundi-<Job-Instanz-ID>",
  "host": "SRV-ERP01",
  "service": "ERP-Update",
  "message": "Der Job ist fehlgeschlagen."
}
```

Die Entwarnung trägt denselben `key` und `"status": "ok"`.

**Überleg vorher, ob Anwender das sehen sollen.** Ein fehlgeschlagener Job auf einem einzelnen PC interessiert die IT, nicht
die Belegschaft. Für Ausfälle von Servern und Diensten ist ein [Monitoring](monitoring.md) die bessere Quelle. Nutzt du
PRTG, gibt es von baramundi Sensoren für die bMS; deren Alarme kommen über die PRTG-Anbindung zu Notiflag.

## Quellen

- [Proactive Connect API: Anleitung und Beispiele](https://github.com/baramundisoftware/Proactive-Connect)
- [PowerShell-Modul bConnect](https://github.com/baramundisoftware/PS-bConnect)
- [bConnect-Mock mit den API-Schemas 2025 R2 bis 2026 R2](https://github.com/baramundisoftware/bConnect-Mock)
- [n8n-Node für bConnect](https://github.com/baramundisoftware/n8n-bConnect-connector)
- [PRTG-Sensoren für die bMS](https://github.com/baramundisoftware/PRTG-Sensors)
- [Release Notes bMS 2026 R2 (PDF)](https://cms.baramundi.com/fileadmin/Produkt/01_Management_Suite/Release_Notes/ReleaseNotes_2026R2.pdf)
- [Neuerungen im Proactive Hub](https://www.baramundi.com/en/products/baramundi-proactive-hub-updates)
- [perform2work (Produktseite)](https://www.baramundi.com/en-us/products/baramundi-proactive-hub/perform2work)

Die Produktseiten und die Release Notes konnten wir nur in Auszügen über eine Suchmaschine lesen, die
[baramundi-Dokumentation](https://docs.baramundi.com/) selbst gar nicht. „Nicht gefunden“ heißt hier deshalb nicht
„gibt es nicht“.
