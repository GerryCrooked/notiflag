---
id: rules-import-export
title: Regeln importieren und exportieren
seo_title: Regeln als JSON importieren und exportieren, mit KI-Promptvorlagen
description: Regeln für stillen Alarm und Monitoring als JSON exportieren, tausende Regeln per Skript oder KI-Assistent vorbereiten und nach einer Prüfung importieren.
lang: de
slug: regeln-import-export
order: 20
---

# Regeln importieren und exportieren

Ab Version 0.11.0. Beide Arten von Regeln lassen sich als JSON-Datei sichern, bearbeiten und wieder importieren:

- [Regeln des stillen Alarms](stiller-alarm.md#regeln-andere-empfänger-je-nach-auslöser): Wer den Alarm auslöst, entscheidet, wer ihn bekommt.
- [Regeln für Monitoring-Meldungen](monitoring.md#regeln): Die Meldung entscheidet, was Benutzer lesen und wer es liest.

So behältst du vor einer großen Änderung eine Kopie, überträgst Regeln vom Testserver auf den echten oder bereitest viele
Regeln auf einmal vor: mit einer Tabelle, einem Skript oder einem KI-Assistenten. Weiter unten findest du
[Promptvorlagen](#promptvorlagen-für-ki-assistenten) dafür.

## Grenzen, Schlagwörter, Filter

- Höchstens **5000 Regeln je Art**. Es gilt die erste passende Regel, von oben nach unten.
- Jede Regel kann bis zu **10 Schlagwörter** tragen, etwa `standort-nord`, `kritis` oder `import-2026-12-15`:
  Kleinbuchstaben, Ziffern, `-`, `_` und `.`, je höchstens 40 Zeichen.
- Der Filter über jeder Liste sucht in Namen, Mustern, Texten, Empfängern und Schlagwörtern. Mehrere Wörter müssen alle
  passen. `tag:standort-nord` zeigt nur Regeln mit genau diesem Schlagwort; ein Klick auf ein Schlagwort in der Liste tut
  dasselbe.
- **Alle angezeigten löschen** löscht nach einer Rückfrage alles, was der Filter zeigt. Zusammen mit dem Schlagwort eines
  Imports (siehe unten) entfernst du so die Regeln eines Imports in einem Schritt. Eine Liste genau so zurückholen, wie sie
  war, geht mit [Rückgängig](#rückgängig-und-frühere-stände).
- Listen mit mehr als 50 Zeilen haben Seiten. Die Reihenfolge änderst du mit ↑ und ↓, mit **Verschieben…**, per Ziehen
  oder mit Alt+↑ und Alt+↓ (siehe [Ordner](#ordner)); für große Umbauten exportieren, bearbeiten und wieder importieren.

## Ordner

Ab Version 0.12.0. Regeln lassen sich in Ordner legen, zum Beispiel nach Standort oder Abteilung, mit Unterordnern bis zu
**3 Ebenen** (`Standort Nord/EDV`). Ordner klappst du auf und zu. **Alle auf** und **Alle zu** wirken auf die ganze Liste,
und der Zustand bleibt in deinem Browser gespeichert.

**Es gilt weiterhin die erste passende Regel von oben nach unten.** Ausgewertet wird der Baum so, wie er ausgeklappt
dasteht. Die laufende Nummer an jeder Regel ist ihr Platz in dieser Reihenfolge, auch in einem Ordner. Die Regeln eines
Ordners stehen immer zusammen, und ein Ordner steht dort, wo seine erste Regel steht. Kommt eine Regel in einen Ordner,
landet sie an dessen Ende, außer du wählst unter **Verschieben…** „An den Anfang“.

- **Ordner anlegen:** im Formular der Regel das Feld **Ordner** ausfüllen, oder eine Regel mit **Verschieben…** in einen
  neuen Ordner legen. Ein Ordner besteht, solange eine Regel darin liegt, und hat keinen eigenen Zustand.
- **Verschieben:** Regeln und ganze Ordner mit ↑ und ↓ innerhalb ihres Ordners, mit **Verschieben…** in einen anderen
  Ordner (an seinen Anfang oder sein Ende), per Ziehen (auf eine Regel: davor; auf die obere Hälfte eines Ordners:
  davor; auf die untere Hälfte: an sein Ende) oder mit Alt+↑ und Alt+↓. Hat die Liste mehrere Seiten, erscheinen beim
  Ziehen über und unter der Liste Leisten: Hältst du die Regel kurz darauf, blättert die Liste um. Am Rand
  der Liste oder des Fensters scrollt sie mit. Würden danach Regeln [nie mehr greifen](#regeln-die-nie-greifen), fragt Notiflag
  vorher nach und nennt sie. Die Knöpfe stehen an der gewählten Regel, für einen Ordner in seinem Menü **Ordner**.
- **Zugeklappte Ordner** zeigen, welche Plätze ihre Regeln haben, wie viele es sind, wie viele ausgeschaltet sind und wie
  viele nie greifen.
- Der **Filter** klappt Ordner mit Treffern automatisch auf.
- Das Menü **Ordner** eines Ordners hat: alle einschalten bzw. ausschalten, Schlagwort ergänzen, exportieren, umbenennen,
  löschen. Umbenennen auf den Namen eines vorhandenen Ordners legt beide nach einer Rückfrage zusammen. Dasselbe (außer Umbenennen) gibt es für alle Regeln, die ein Filter zeigt. Einen Ordner auszuschalten heißt,
  seine Regeln auszuschalten. Einschalten, Ausschalten, Schlagwort und Löschen lassen sich [rückgängig
  machen](#rückgängig-und-frühere-stände).
- Schlagwörter bleiben daneben bestehen: Ordner regeln Platz und Reihenfolge, Schlagwörter das Suchen.

Monitoring-Regeln lassen sich ab 0.12.0 wie die des stillen Alarms aus- und einschalten. Eine ausgeschaltete Regel wird
übersprungen.

Nach dem Update auf 0.12.0 liegen alle vorhandenen Regeln ohne Ordner in unveränderter Reihenfolge da.

## Regeln, die nie greifen

Es gilt die erste passende Regel. Eine Regel weiter unten greift nie, wenn eine eingeschaltete Regel darüber schon alles
nimmt, was sie nehmen würde. Die Liste zeigt dann an dieser Regel: *Greift nie: Regel 1 „Empfang“ kommt vorher*, mit einem
Knopf, der zu Regel 1 springt. Dieselbe Warnung erscheint nach dem Speichern und in der Importvorschau. Sie blockiert
nichts: Vielleicht soll die Reihenfolge als Nächstes geändert werden.

Gemeldet werden nur sichere Fälle:

- **Monitoring**: Ein früheres Muster passt auf alles, worauf ein späteres passt, etwa dasselbe Muster, `*` vor allem
  anderen oder `mail*` vor `mail01/*`. Dazu muss die frühere Regel für dieselbe Quelle oder für alle Quellen gelten.
- **Stiller Alarm**: Jeder Auslöser der späteren Regel ist durch einen Auslöser der früheren abgedeckt: derselbe Benutzer,
  dieselbe AD-Gruppe, Entra-ID-Gruppe oder derselbe Entra-ID-Benutzer, eine OU oder eine darüber, oder ein Rechnermuster,
  das das spätere einschließt (`PC-EMPFANG-*` vor `PC-EMPFANG-01`). Benachrichtigungsgruppen zählen mit ihren Mitgliedern.
  Ausgeschaltete Regeln bleiben außen vor.
- Hängt es davon ab, wer zu einer Verzeichnisgruppe gehört (eine AD- oder Entra-ID-Gruppe vor einem einzelnen Benutzer),
  gibt es keine Warnung: Das kann Notiflag nicht sicher wissen.

## Exportieren

**Import und Export → Exportieren** unter **Regeln → Stiller Alarm** bzw. **Regeln → Monitoring** lädt
`notiflag-alarm-rules-<datum>.json` bzw. `notiflag-monitoring-rules-<datum>.json` herunter:

```json
{
  "format": "notiflag-alarm-rules",
  "version": 1,
  "exported_at": "2026-12-15T09:30:00Z",
  "exported_by": "Notiflag 0.11.0",
  "names": { "entra-group:3f2a…": "Personal" },
  "rules": [
    {
      "id": "6c1e…", "name": "Personal an Geschäftsführung", "enabled": true, "tags": ["personal"],
      "sources": ["entra-group:3f2a…"], "targets": ["team:Geschäftsführung"],
      "escalation": null, "fallback": "off", "fallback_targets": [],
      "title": null, "message": null
    }
  ]
}
```

`names` dient nur dem Lesen: Darin stehen die Anzeigenamen von Entra-ID-Gruppen und -Benutzern. Beim Import zählt nur
die GUID.

Die Datei enthält Gruppennamen, Benutzernamen und Computermuster deiner Organisation. Bewahre sie auf wie andere
Konfigurationsdaten und gib sie nur an einen KI-Dienst, den deine Organisation für solche Daten freigegeben hat.

Regeln für das Monitoring haben ab 0.14 die Dateiversion 2. Die Datei nennt die Quelle einer Regel mit ihrem **Namen**,
denn die interne ID ist auf jedem Server eine andere. Ein Server vor 0.14 lehnt solche Dateien ab, damit eine Regel für
eine Quelle dort nicht plötzlich für alle gilt. Die Regeln des stillen Alarms bleiben bei Version 1.

## Importieren

**Importieren…** liest eine Datei und lässt sie vom Server prüfen, **ohne etwas zu speichern**. Du siehst, wie viele
Regeln die Datei enthält, wie viele es danach sind, und jedes Problem mit der Nummer der Regel in der Datei, etwa eine
unbekannte Benachrichtigungsgruppe oder Quelle, einen doppelten Regelnamen oder eine Empfängerart, die der Server nicht kennt
(AD-Arten brauchen `AD_ENABLED=yes`, Entra-Arten `ENTRA_ENABLED=yes`).

| Option | Bedeutung |
|---|---|
| **Abgleichen** (Standard) | Regeln, die die Datei nennt, werden aktualisiert und behalten ihren Platz; neue kommen ans Ende; alle anderen bleiben unverändert |
| **Auch Regeln löschen, die nicht in der Datei stehen** | Nur beim Abgleichen, aus. Die Vorschau nennt vorher, welche das wären |
| **Hinter den vorhandenen Regeln anhängen** | Die Regeln der Datei kommen ans Ende, mit neuen IDs. Namen dürfen noch nicht vorkommen |
| **Alle Regeln ersetzen** | Die Datei wird zur vollständigen Liste. Regeln mit `id` behalten sie. Fragt vorher mit der Zahl der Regeln, die wegfallen |
| **Schlagwort für jede importierte Regel** | Vorgeschlagen: `import-<datum>`. Mit `tag:import-…` findest du die importierten Regeln wieder. Beim Abgleichen bekommen es nur neue Regeln |

### Abgleichen

So spielst du eine überarbeitete Datei ein, ohne die Liste neu aufzubauen:

- **Zuordnung**: Regeln für den stillen Alarm über den **Namen**, Monitoring-Regeln über **Muster und
  Quelle** (vor 0.14 nur das Muster), jeweils ohne Groß-/Kleinschreibung. Die `id` zählt dabei nicht. Gibt es einen Namen oder ein Muster mit derselben Quelle mehrfach – in der Liste oder in
  der Datei –, ist das ein Problem: Welche Regel gemeint ist, wird nicht geraten.
- **Vorschau**: „x neu, x geändert, x unverändert, x entfallen“. *Was sich ändert* zeigt je Regel jedes Feld mit altem
  und neuem Wert, *Nicht in der Datei* die Regeln, die die Datei nicht nennt.
- **Schlagwörter**: Eine aktualisierte Regel bekommt die Schlagwörter aus der Datei. Schlagwörter früherer Importe
  (`import-…` und das Schlagwort dieses Imports) bleiben stehen. Deshalb meldet der zweite Import derselben Datei
  „0 neu, 0 geändert“ und ändert nichts.
- **Zwischendurch geändert**: Hat jemand die Liste nach der Vorschau geändert, speichert *Übernehmen* nichts; die Vorschau
  wird neu erstellt und du siehst sie dir noch einmal an.

**Übernehmen** geht erst, wenn es kein Problem gibt: Ein Import wird ganz oder gar nicht gespeichert. Änderungen gelten
sofort für neue Alarme und Meldungen; offene Alarme behalten die Regel, unter der sie ausgelöst wurden.

Angenommen werden eine exportierte Datei und die bloße Liste von Regeln (`[ {…}, {…} ]`). Eine Datei der anderen Art wird
abgelehnt, ebenso eine aus einer neueren Notiflag-Version. Dateien der Version 1 bleiben lesbar; ihre Monitoring-Regeln
gelten für alle Quellen.

## Rückgängig und frühere Stände

Vor jedem Import, jedem **Alle angezeigten löschen** und jeder gelöschten Regel sichert der Server die Liste, wie sie war.
Die Meldung nach der Änderung hat einen Knopf **Rückgängig**. **Frühere Stände…** listet die letzten **10 Stände** je
Liste mit Zeit, was die Liste danach geändert hat, Zahl der Regeln und wer die Änderung gemacht hat; **Wiederherstellen**
holt einen zurück.

- Wiederhergestellt wird die Liste genau so, wie sie war: die Regeln mit Reihenfolge, Schlagwörtern und an/aus.
- Die jetzige Liste wird vorher gesichert, so lässt sich auch eine Wiederherstellung rückgängig machen.
- Nennt ein Stand eine Benachrichtigungsgruppe, die inzwischen gelöscht oder umbenannt wurde, wird nichts geändert. Die
  Meldung nennt die Gruppen; lege sie unter **Benachrichtigungsgruppen** wieder an und stelle dann wieder her.
- Gibt es die Quelle einer Regel nicht mehr, kommt die Regel trotzdem zurück, markiert mit *Quelle fehlt*.
- Eine Änderung, nach der die Liste gleich bleibt (etwa ein Abgleich mit derselben Datei), sichert keinen Stand.
- Die Stände liegen in der Datenbank und überstehen einen Neustart. Jede Liste behält ihre eigenen 10; ältere fallen weg.

## Dateiformat

Die vollständige Beschreibung, auch für KI-Assistenten und Validatoren, steht in den JSON-Schemas:

- Stiller Alarm: [`notiflag-alarm-rules.v1.schema.json`](https://raw.githubusercontent.com/GerryCrooked/notiflag/main/docs/schemas/notiflag-alarm-rules.v1.schema.json)
- Monitoring: [`notiflag-monitoring-rules.v2.schema.json`](https://raw.githubusercontent.com/GerryCrooked/notiflag/main/docs/schemas/notiflag-monitoring-rules.v2.schema.json)

**Regel des stillen Alarms**

| Feld | Bedeutung |
|---|---|
| `name` | Pflicht, eindeutig (ohne Groß-/Kleinschreibung), höchstens 60 Zeichen |
| `enabled` | `true` oder `false`. **Fehlt es, ist die Regel ausgeschaltet** |
| `sources` | Pflicht: wer den Alarm auslöst, mindestens ein Empfänger (siehe unten). Ein Treffer genügt |
| `targets` | Wer den Alarm sieht. Leer = alle Computer |
| `escalation` | `null` = wie *Für alle anderen*, `[]` = keine, oder Stufen `{"minutes": 3, "all": false, "targets": [...]}` (1–1440 Minuten, höchstens 10) |
| `fallback`, `fallback_targets` | Wenn keiner der Empfänger online ist: `null` = wie *Für alle anderen*, `"off"`, `"all"` oder `"targets"` mit `fallback_targets` |
| `title`, `message` | `null` = Texte von *Für alle anderen*. Platzhalter `{user}` `{computer}` |
| `folder` | Optional: Ordner, Ebenen getrennt durch `/`, höchstens 3 (siehe [Ordner](#ordner)) |
| `tags`, `id` | Optional |

**Regel für Monitoring-Meldungen**

| Feld | Bedeutung |
|---|---|
| `name` | Optional, höchstens 60 Zeichen. Fehlt das Feld beim Abgleichen, bleibt der Name (ab 0.14) |
| `source` | Optional: Name der einen Quelle, für die die Regel gilt, ohne Groß-/Kleinschreibung. Sie muss vor dem Import existieren. Leer = alle Quellen (ab 0.14) |
| `pattern` | Pflicht. `*` und `?`, ohne Groß-/Kleinschreibung, verglichen mit `host/dienst`, dem Schlüssel und dem Titel; muss den ganzen Text treffen |
| `title`, `message` | `title` Pflicht. Platzhalter `{host}` `{service}` `{title}` `{message}` |
| `severity` | `""` = wie gemeldet, `"error"`, `"warning"`, `"info"` |
| `targets` | Wer die Meldung sieht. Leer = alle Computer |
| `enabled` | `true` oder `false`. Fehlt es, ist die Regel **eingeschaltet** (Dateien vor 0.12.0) |
| `folder` | Optional: Ordner, wie beim stillen Alarm |
| `tags`, `id` | Optional |

**Empfänger** schreibst du `art:wert`, wie überall in Notiflag (siehe [Empfänger](empfaenger.md)):
`host:PC-FIN-*`, `user:anna`, `group:CN=Personal,OU=Gruppen,DC=firma,DC=local`, `ou:OU=Vertrieb,DC=firma,DC=local`,
`team:Empfang`, `entra-group:<Objekt-ID>`, `entra-user:<Objekt-ID>`. Benachrichtigungsgruppen müssen vor dem Import
existieren.

## KI-Vorlage

Neben **Importieren…** lädt **KI-Vorlage** ein ZIP für die jeweilige Regelart herunter. Damit lässt du einen
KI-Assistenten eine Importdatei vorbereiten, zum Beispiel aus einer Liste eurer Gruppen aus Entra ID:

- `prompt.md`: der Text für die KI. Er erklärt das Format, dass die erste passende Regel von oben gilt, und die
  Schreibweise der Auslöser und Empfänger. Er weist die KI an, bei unklaren Zuordnungen nachzufragen, statt Gruppen
  zu erfinden. Eingesetzt sind die Empfängerarten, die auf deinem Server eingeschaltet sind, und die Namen deiner
  Benachrichtigungsgruppen. Unten fügst du deine Unterlagen ein.
- das JSON-Schema der Regelart, dasselbe wie unter [Dateiformat](#dateiformat)
- `beispiel.json`: einige typische Regeln
- `LIESMICH.md`: Ablauf und Datenschutzhinweis

Die Texte sind auf Deutsch, wenn die Oberfläche Deutsch ist, sonst auf Englisch.

**Datenschutz:** Gib nur Gruppennamen und Objekt-IDs weiter, keine Benutzer- oder Mitgliederlisten, und nur an einen
KI-Dienst, den deine Firma dafür zugelassen hat. Aus deinem Notiflag enthält die Vorlage nur die Namen der
Benachrichtigungsgruppen, bei Monitoring-Regeln auch die der Quellen (ab 0.14), und welche Empfängerarten eingeschaltet sind.

Die Datei der KI öffnest du mit **Importieren…**. Die Vorschau prüft jede Regel, gespeichert wird erst mit
**Übernehmen**.

Das Schema in der Vorlage und unter `docs/schemas` baut der Server aus denselben Grenzen, mit denen er beim Import
prüft. Ein Test stellt sicher, dass beides übereinstimmt.

## Promptvorlagen für KI-Assistenten

Für Aufgaben, die die KI-Vorlage nicht abdeckt (Fehler analysieren, vorhandene Regeln aufräumen), stehen hier weitere
Vorlagen.

Kopiere eine Vorlage, ersetze die Teile in `<…>` und füge deine Daten darunter ein. Das Ergebnis prüfst du mit der
Vorschau des Imports: Sie findet jeden formalen Fehler, bevor etwas gespeichert wird. Ob eine Regel tut, was du meinst,
kannst nur du beurteilen; beim stillen Alarm testest du danach mit **Welche Regel greift?**.

Entferne oder pseudonymisiere personenbezogene Daten, bevor du sie einfügst, wenn der KI-Dienst dafür nicht
freigegeben ist. Objekt-IDs und Namen von Gruppen genügen in der Regel.

Die Vorlagen sind auf Englisch, weil KI-Assistenten Formatregeln so am zuverlässigsten befolgen. Antworten und Texte für
Benutzer bekommst du trotzdem auf Deutsch, wenn du bei `<language>` „German“ einsetzt.

### Regeln des stillen Alarms aus einer Gruppenliste vorbereiten

```text
You prepare an import file for "Notiflag", a status bar for Windows desktops with a silent alarm.
The file format is described by this JSON schema:
https://raw.githubusercontent.com/GerryCrooked/notiflag/main/docs/schemas/notiflag-alarm-rules.v1.schema.json

Rules:
- Rules are tried from top to bottom; the first switched-on rule whose "sources" fit the person raising the
  alarm applies. Put specific rules before general ones.
- Recipients are "kind:value": entra-group:<object ID>, entra-user:<object ID>, group:<AD DN>, ou:<AD DN>,
  user:<sAMAccountName>, team:<notification group>, host:<computer pattern>. Use only kinds and values that appear in
  my data or my list of notification groups. Never invent object IDs.
- Prefer user groups as "sources"; computer names do not work on terminal servers.
- Set "enabled": true, "escalation": null, "fallback": null, "title": null, "message": null unless I ask otherwise.
- Every rule gets the keyword "<keyword, e.g. import-2026-12-15>" in "tags".
- Rule names: unique, at most 60 characters, readable, in <language> (e.g. "Personal an Geschäftsführung").
- Output only the JSON object {"format":"notiflag-alarm-rules","version":1,"rules":[…]} and nothing else.
  After it, list in plain text (in <language>) every line of my data you could not turn into a rule, and why.

What I want: <e.g. an alarm from each department goes to its team leads and to reception; the works council only to
the works council chair>.

My notification groups: <e.g. Empfang, Geschäftsführung, IT-Bereitschaft>

My groups (CSV with object ID and display name):
<hier einfügen>
```

Eine Gruppenliste aus Entra ID exportierst du im Microsoft Entra Admin Center (**Gruppen → Alle Gruppen → Gruppen
herunterladen**) oder mit Microsoft Graph PowerShell:

```powershell
Get-MgGroup -All -Property Id,DisplayName,SecurityEnabled,GroupTypes |
  Select-Object Id, DisplayName, SecurityEnabled, @{n='GroupTypes'; e={$_.GroupTypes -join ';'}} |
  Export-Csv groups.csv -NoTypeInformation -Encoding UTF8
```

### Monitoring-Regeln aus Meldungstexten vorbereiten

```text
You prepare an import file for "Notiflag". Notiflag turns technical monitoring alerts into messages users understand.
The file format is described by this JSON schema:
https://raw.githubusercontent.com/GerryCrooked/notiflag/main/docs/schemas/notiflag-monitoring-rules.v2.schema.json

Rules:
- "pattern" uses * (any text, also across "/") and ? (one character), case-insensitive, and must match the WHOLE
  text. It is compared with "host/service", the alert key and the alert title. Example: "mail*/*" matches every
  alert of hosts starting with "mail".
- Rules are tried from top to bottom; the first match wins. Specific patterns first.
- "source" limits a rule to one source, by its name. Leave it out for all sources. Use only sources I name.
- "title" and "message" are for users without IT knowledge: what does not work, what they should do, in <language>.
  Placeholders: {host} {service} {title} {message}. Keep titles under 120 characters.
- "severity": "error" for outages, "warning" for degradations, "info" for notices, "" to keep what the monitoring says.
- "targets": [] means every computer. Use only recipients I name.
- Every rule gets the keyword "<keyword>" in "tags".
- Output only {"format":"notiflag-monitoring-rules","version":2,"rules":[…]}, then in plain text (in <language>)
  which alerts you left out and why.

My monitoring system: <e.g. Zabbix, Checkmk, PRTG>
Alerts that should reach users (host, service, typical alert text):
<hier einfügen>
```

### Herausfinden, warum ein Import fehlschlug

```text
Notiflag refused my rule import. The file format is described by this JSON schema:
<schema link from above for the kind of rules>

Below are the problems Notiflag reported (the rule number counts from 1 in the file) and the file itself.
For each problem: explain the cause in one sentence (in <language>) and show the corrected rule. Do not change rules
without a problem. At the end, output the complete corrected file as JSON.

Facts about my server: AD connected: <yes/no>. Entra ID connected: <yes/no>.
Existing notification groups: <names>.

Problems:
<Problemliste aus der Vorschau des Imports einfügen>

File:
<Datei einfügen>
```

### Vorhandene Regeln prüfen lassen

```text
Here is an export of my Notiflag rules (<silent alarm / monitoring>). Format:
<schema link from above for the kind of rules>

Rules are tried from top to bottom; the first switched-on rule that fits applies. Please check and report in
<language>, without changing the file:
1. Rules that can never apply because an earlier rule always fits first.
2. Rules that do the same, or nearly the same.
3. Silent alarm: confidential alarms (for example for HR or the works council) whose "fallback" is null or "all",
   so that they may reach every computer when no recipient is online.
4. Monitoring: patterns that probably match more than intended (for example "*" or "*a*").
5. Texts users may not understand.
Order the findings by risk. Then propose a corrected order.

Export:
<Datei einfügen>
```

## API

Dasselbe gibt es für Skripte, siehe [API](api.md#regeln).
