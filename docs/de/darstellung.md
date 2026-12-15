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
