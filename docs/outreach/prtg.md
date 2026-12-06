# PRTG

## Wege (Recherche 06.12.2026)

- **PRTG Sensor Hub** (https://www.paessler.com/sensor-hub): führt Sensoren, Skripte von Paessler und
  Nutzern sowie Geräte- und **Benachrichtigungsvorlagen**; Filter „Notifications“ vorhanden. Einreichung über
  „Submit your script“. Laut Paessler-Hilfeartikel: Name, E-Mail, Angaben zum Skript und **Link auf das
  Projekt** (GitHub empfohlen, Open-Source-Lizenz); der Support prüft und nimmt auf.
  Am 06.12. nachgelesen: Die Sensor-Hub-Seite hat Filter mit „Notifications“ und nennt ausdrücklich
  „device and notification templates“ → Benachrichtigungsskripte passen. Das Einreichformular selbst steckt in
  der Seite (Anker „submit your script“) und ließ sich nicht maschinell lesen: Felder beim Ausfüllen sehen.
  Hinweis der Seite: „These scripts are not part of PRTG and Paessler does not support them.“
- Alternative: Beitrag in der Paessler Knowledge Base als Frage/Antwort („How can PRTG notify me …?“, Tag
  `custom-script-exe`) **[PRÜFEN, ob die KB noch Beiträge annimmt]**.

## Vor dem Einreichen

**PRTG selbst wurde noch nicht getestet** (README: Skript mit PowerShell 7 gegen einen Testserver, PRTG läuft
nur unter Windows). Vor einer Einreichung einmal in einer echten PRTG-Installation (Trial reicht) prüfen:
Skript in `Notifications\EXE` des PRTG-Programmordners, Vorlage *Execute Program*, Down → Up.

## Skript

`integrations/prtg/notiflag.ps1` – Execute Program, Windows PowerShell 5.1 oder 7, alle PRTG-Zustände;
alternativ `http-action-payload.txt` für *Execute HTTP Action*.

## Text (EN)

> **Notiflag – PRTG alerts on every Windows desktop**
>
> Shows PRTG sensors going Down (or Warning) to all users as a slim coloured bar at the edge of every
> Windows desktop, with a green all-clear when the sensor is Up again. The PowerShell notification script
> builds the JSON for Notiflag's webhook from any sensor message and handles all PRTG states; if you cannot
> place a script on the PRTG server, the built-in HTTP action works too.
>
> Notiflag is a self-hosted server (Docker) with a native Windows client; free up to 10 PCs.
> Guide: https://notiflag.de/en/integrations/prtg/
> Code: https://github.com/GerryCrooked/notiflag/tree/main/integrations/prtg
