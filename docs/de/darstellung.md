---
id: appearance
title: Darstellung und Töne
seo_title: Statusleiste anpassen: Darstellung und Töne – Doku
description: Name, Farbe, Logo, Sprache, Position und Höhe der Statusleiste einstellen – dazu Vollbild-Verhalten, eigene Bezeichnungen und Töne.
lang: de
slug: darstellung
order: 10
---

# Darstellung und Töne

Alles, was Anwender sehen und hören, stellst du unter **Einstellungen** ein. Nach **Speichern** gilt es sofort
auf allen Clients – ohne Neuverteilung.

## Branding

| Einstellung | Standard | Hinweise |
|---|---|---|
| *Name* | Notiflag | Steht in der Weboberfläche (und beim Dienstleister im Hub). Höchstens 70 Zeichen |
| *Untertitel* | Standardtext der Sprache | Zeile unter dem Namen in der Weboberfläche. Höchstens 140 Zeichen |
| *Farbe* | `#1f3a5f` | Farbe der Seitenleiste in der Weboberfläche |
| *Sprache* | Englisch | Sprache der Weboberfläche und der Standardtexte auf der Leiste (siehe unten) |
| *Logo* | – | PNG, JPEG oder WebP, höchstens 1 MB. *Logo entfernen* setzt es zurück |

## Die Leiste

**Einstellungen → Leiste**:

| Einstellung | Standard | Bereich | Hinweise |
|---|---|---|---|
| *Position* | Oben | Oben, Unten | |
| *Höhe (px)* | 44 | 24–160 | Normale Höhe, wird pro Monitor nach DPI skaliert |
| *Höhe bei neuer Meldung (px)* | 88 | Höhe – 300 | Eine neue Meldung erscheint zuerst größer … |
| *…für (s)* | 5 | | … und schrumpft nach dieser Zeit |
| *„Behoben“ anzeigen für (s)* | 90 | 0–3600 | So lange bleibt die grüne Leiste „Behoben“ sichtbar |
| *Auf jedem Monitor anzeigen* | an | | Aus = nur auf dem Hauptmonitor |
| *Über Vollbildfenstern sichtbar bleiben* | an | | Siehe [Windows-Client](windows-client.md#vollbild-und-remotedesktop) |
| *Wenn eine Remotedesktop-Sitzung einen Monitor ausfüllt* | Ausblenden | | Ausblenden, darüber anzeigen oder (experimentell) aus dem Vollbild nehmen |
| *Bezeichnungen vor dem Titel* | Standardtext der Sprache | | Das Etikett vor dem Titel pro Art. Leer: „Störung“, „Eingeschränkt“, „Hinweis“, „Behoben“, „Stiller Alarm“ in der Serversprache |

Die Vorschau oben auf der Seite **Meldungen** zeigt, wie die Leiste mit diesen Einstellungen aussieht.

Leere Bezeichnungen folgen der eingestellten Sprache. Installationen bis 0.7 hatten die englischen Begriffe fest
gespeichert; unveränderte Werte werden beim Update geleert und folgen danach ebenfalls der Sprache.

## Server nicht erreichbar

Ohne diese Einstellung zeigen Clients, die den Server nicht mehr erreichen, weiter den zuletzt bekannten Stand – und
sonst nichts; `server unreachable` steht dann nur im [Client-Log](windows-client.md#log). Unter **Einstellungen →
Leiste → Server nicht erreichbar** legst du fest, dass sie nach einer Weile eine eigene Meldung zeigen.

| Einstellung | Standard | Bereich | Hinweise |
|---|---|---|---|
| *Meldung anzeigen, wenn der Server nicht erreichbar ist* | aus | | Aus = alles wie bisher. Die Felder darunter sind dann ausgegraut |
| *Auslösen nach* | 3 Minuten | 1–60 Minuten oder 2–100 fehlgeschlagene Verbindungsversuche | Werte außerhalb begrenzt der Server |
| *Art der Meldung* | Einschränkung | Hinweis, Einschränkung, Störung | Farbe und Bezeichnung wie bei normalen Meldungen |
| *Titel* | „Netzwerkstörung“ | bis 120 Zeichen | Leer: Standardtext der Serversprache |
| *Text* | „Die Verbindung zum Statusserver ist unterbrochen. Die IT ist informiert, bitte nicht anrufen.“ | bis 1500 Zeichen | `{since}` wird zur Uhrzeit (HH:MM) des ersten fehlgeschlagenen Versuchs |

Eine Vorschau unter den Feldern zeigt, wie die Meldung in der Leiste aussieht.

So verhält sich der Client:

- **Minuten** zählen ab dem ersten fehlgeschlagenen Versuch. Hat der Client den Server seit seinem Start noch nie
  erreicht (Neustart oder Anmeldung, während der Server weg ist), zählen sie ab dem Start des Clients.
- **Versuche** zählen die fehlgeschlagenen Verbindungsversuche. Zwischen zwei Versuchen wartet der Client immer länger:
  5 s nach dem ersten Fehlschlag, 10 s nach dem zweiten, … höchstens 60 s. Bis zum n-ten Versuch vergehen also
  5 + 10 + … Sekunden: für 5 Versuche 5 + 10 + 15 + 20 = 50 Sekunden, für 20 Versuche etwa 14 Minuten. Scheitert ein
  Versuch erst nach dem Warten auf eine Antwort (bis zu 45 s, etwa wenn eine Firewall Pakete verwirft), dauert es
  entsprechend länger. Die Weboberfläche zeigt die Rechnung unter dem Feld.
- Die Meldung steht **zusätzlich** zu den zuletzt bekannten Meldungen, an erster Stelle. Sie gilt nur auf diesem
  Computer und geht nie an den Server.
- Sie spielt **keinen Ton** – sonst piepen bei einem Netzausfall alle Computer gleichzeitig. Vollbild, Remotedesktop
  und Monitore behandelt der Client wie bei jeder anderen Meldung.
- Die erste erfolgreiche Antwort des Servers nimmt sie sofort weg; danach gilt wieder der Stand des Servers.
- Der Client speichert die Einstellung in `%LOCALAPPDATA%\Notiflag\offline.json`, sobald sie sich ändert, zusammen
  mit dem Aussehen der Leiste (Position, Höhe, Bezeichnungen). Nur so erscheint die Meldung auch nach einem Neustart
  oder einer neuen Anmeldung, während der Server weg ist. Meldungen speichert er dort nicht: eine alte Störung nach
  einem Neustart wieder anzuzeigen, könnte falsch sein. Ist die Einstellung aus, löscht der Client die Datei.
- Ab Client 0.13. Ältere Clients ignorieren die Einstellung; ein neuer Client an einem älteren Server zeigt nichts.

### Gegenprüfung: das Netz oder nur der Server?

Steht der Server zum Beispiel in der Cloud und fällt aus, während das Netz beim Kunden läuft, hat die IT ein Problem –
die Anwender nicht. Dafür trägst du bis zu 5 **Prüfziele** ein, jeweils mit einem Namen für das Log:

- `host:port` für eine TCP-Verbindung, z. B. `dc01.firma.local:445` oder `8.8.8.8:53`
- eine Webadresse, z. B. `https://www.example.com`. Jede Antwort zählt als erreichbar, auch 4xx und 5xx; nur
  Zeitüberschreitung, DNS- oder Verbindungsfehler zählen als nicht erreichbar.

Am besten mindestens ein lokales Ziel (Domain-Controller, Fileserver) und eines außerhalb deines Netzes.

Ist die Schwelle erreicht, prüft der Client alle Ziele gleichzeitig, je 3 Sekunden lang, und wiederholt das
höchstens alle 30 Sekunden, solange der Server weg ist:

| Notiflag-Server | Prüfziele | Bewertung | Anzeige |
|---|---|---|---|
| nicht erreichbar | keine eingetragen | keine Unterscheidung möglich | Meldung für alle |
| nicht erreichbar | mindestens eines nicht erreichbar | Netz- bzw. Internetausfall | Meldung für alle |
| nicht erreichbar | **alle** erreichbar | nur der Notiflag-Server hat ein Problem | **nur** die Admin-Meldung bei den Admin-Empfängern; alle anderen sehen nichts Neues |

Ändert sich das Ergebnis, wechselt die Anzeige beim nächsten Prüfzyklus. Kommt der Server zurück, verschwinden beide
Meldungen sofort. Bis die erste Prüfung fertig ist (gut 3 Sekunden), zeigt der Client noch nichts.

**Admin-Empfänger** wählst du wie die Empfänger einer Meldung: Computer, AD-Benutzer, -Gruppen und OUs, Entra ID,
Benachrichtigungsgruppen. Der Server entscheidet für jeden Computer und Benutzer selbst, ob er dazugehört, und
schickt ihm nur dieses Ja oder Nein mit *Titel für Admins* und *Text für Admins* (leer: „Notiflag-Server nicht
erreichbar“ / „Das Netzwerk läuft, aber der Notiflag-Server antwortet seit {since} nicht. Bitte den Server
prüfen.“). Gruppen werden also nicht auf den Computern aufgelöst, und kein Computer bekommt eine Liste von Personen.
Weil der Client die Antwort in `offline.json` speichert, gilt sie auch nach einem Neustart ohne Server. Ändert sich
eine Gruppe, gilt das ab der nächsten Antwort des Servers.

Einen Webhook an das Admin-Team, vom Client ausgelöst, gibt es bewusst nicht: Seine Adresse müsste auf jedem Computer
für jeden Benutzer lesbar liegen und ließe sich missbrauchen. Überwache den Server zusätzlich mit deinem Monitoring
(`GET /health`) – die Clients merken einen Ausfall nur, solange sie laufen.

## Töne

**Einstellungen → Töne**: Für jede Art – stiller Alarm, Störung, Einschränkung, Hinweis, Behoben – wählst du

- *Kein Ton* (Standard),
- einen Windows-Ton (`SystemHand`, `SystemExclamation`, `SystemAsterisk`, `SystemNotification`, `SystemDefault`,
  `Notification.Default`, `Notification.IM`, `Notification.Mail`, `Notification.Reminder`, `Notification.SMS`), oder
- *Eigener Ton (WAV)*: eine WAV-Datei bis 1 MB hochladen. *Anhören* spielt sie im Browser ab.

So klingt es an den Arbeitsplätzen:

- Ein Ton pro neuer Meldung, und zwar der der dringendsten neuen Art. Wird eine Meldung behoben, die gerade zu
  sehen war, spielt der Ton für „Behoben“.
- Meldungen, die beim Start des Clients schon da sind, bleiben stumm.
- Windows-Töne folgen dem Soundschema und der Lautstärke des Computers – stummgeschaltet bleibt stumm.
- Eigene Töne lädt der Client einmal herunter und legt sie in `%LOCALAPPDATA%\Notiflag\sounds` ab.
- Der Computer, der einen stillen Alarm ausgelöst hat, spielt nichts.

## Sprache

*Einstellungen → Branding → Sprache* legt die Sprache der Weboberfläche **und** aller Standardtexte auf den
Arbeitsplätzen fest: Bezeichnungen, Titel und Meldung des stillen Alarms, die Texte zum Übernehmen und das Präfix
PROBEALARM. Was du in diese Felder selbst einträgst, bleibt; leere Felder folgen der Sprache.

Eingebaut:

| Code | Sprache | | Code | Sprache |
|---|---|---|---|---|
| `en` | English (Englisch) | | `ja` | 日本語 (Japanisch) |
| `de` | Deutsch | | `ko` | 한국어 (Koreanisch) |
| `es` | Español (Spanisch) | | `nl` | Nederlands (Niederländisch) |
| `fr` | Français (Französisch) | | `pl` | Polski (Polnisch) |
| `it` | Italiano (Italienisch) | | `pt-br` | Português (Brasil) |
| `tr` | Türkçe (Türkisch) | | `zh-hans` | 简体中文 (vereinfachtes Chinesisch) |

Deutsch und Englisch werden mit dem Produkt gepflegt. Die anderen sind maschinell übersetzt und in der Liste so
gekennzeichnet – Korrekturen sind willkommen (siehe unten).

### Sprache ergänzen oder ändern

Der Bereich **Sprachen** unter *Einstellungen → Allgemein* listet alle Sprachen und wie viele Texte noch fehlen.

- **Texte einer eingebauten Sprache ändern:** *Herunterladen*, die gewünschten Texte bearbeiten, die Datei mit
  demselben Code hochladen. Nur was in deiner Datei steht, ersetzt die eingebauten Texte; *Eigene Datei entfernen*
  stellt sie wieder her.
- **Sprache hinzufügen:** *Englische Vorlage herunterladen*, die Werte übersetzen (die Schlüssel bleiben), mit einem
  neuen Code wie `sv` oder `pt-pt` hochladen. Noch nicht übersetzte Texte erscheinen auf Englisch.
- Hochgeladene Dateien liegen in `LOCALES_DIR` (Standard `/data/locales`, im Daten-Volume). Du kannst
  `<code>.json` auch von Hand dort ablegen; sie erscheint beim nächsten Öffnen der Einstellungen.

Die Datei ist flaches JSON. `_meta` ist optional und gibt den Namen im Sprachmenü an:

```json
{
  "_meta": { "code": "sv", "name": "Svenska", "author": "Dein Name", "reviewed": true },
  "save": "Spara",
  "cancel": "Avbryt"
}
```

Platzhalter wie `{user}`, `{computer}` oder `{n}` genau wie im Englischen lassen – der Upload nennt jeden Text, bei
dem sie abweichen. Schlüssel, die Notiflag nicht kennt, werden ignoriert; eine Datei für eine neuere Version lädt
also trotzdem.

**Texte mit einer Zahl** dürfen statt einer Zeichenkette die Mehrzahlformen deiner Sprache enthalten. `other` ist
Pflicht, die übrigen sind die Kategorien der Sprache (`zero`, `one`, `two`, `few`, `many`); eine Form darf die Zahl
weglassen:

```json
"rules_deleted": { "one": "{count} regel raderad.", "other": "{count} regler raderade." }
```

Eine einfache Zeichenkette funktioniert weiter und gilt für jede Zahl. Dateien mit Mehrzahlformen brauchen Notiflag 0.11
oder neuer.

**Übersetzung teilen:** ein [Übersetzungs-Issue](https://github.com/GerryCrooked/notiflag/issues/new?template=translation.yml)
mit deinen Korrekturen oder der angehängten JSON-Datei anlegen; Pull Requests werden nicht angenommen (siehe
`CONTRIBUTING.md`). Der Autor übernimmt die Texte; die Tests prüfen, dass jede eingebaute Sprache alle Texte mit
denselben Platzhaltern hat.
