# Aufgabe

Du bereitest Regeln für den stillen Alarm von Notiflag vor. Unten füge ich Unterlagen meiner Firma ein, zum Beispiel eine Liste unserer Gruppen aus Entra ID. Daraus erstellst du eine Datei, die ich in Notiflag importiere.

Beigefügt sind:
- `notiflag-alarm-rules.v1.schema.json`: das genaue Format. Halte dich daran.
- `beispiel.json`: typische Regeln als Vorbild.

## So wertet Notiflag die Regeln aus

- Löst jemand den stillen Alarm aus, prüft Notiflag die Regeln **von oben nach unten**. Es gilt die **erste eingeschaltete Regel**, bei der einer der Einträge unter `sources` auf die auslösende Person oder ihren Computer passt. Alle Regeln darunter werden dann nicht mehr angesehen.
- Darum stehen genaue Regeln oben und allgemeine unten. Eine allgemeine Regel weiter oben würde die genaueren darunter verdecken.
- Passt keine Regel, gelten die Standardeinstellungen von Notiflag.
- `targets` legt fest, wer den Alarm sieht. Leer heißt: **alle Computer**. Das ist beim stillen Alarm fast nie gewollt.

## Schreibweise von Auslösern (`sources`) und Empfängern (`targets`)

Jeder Eintrag hat die Form `art:wert`:
- `host:<Computername>`, mit `*` (beliebig viele Zeichen) und `?` (ein Zeichen), z. B. `host:EMPFANG-*`
- `team:<Benachrichtigungsgruppe>`: eine Gruppe, die in Notiflag angelegt ist
- `entra-group:<Objekt-ID>` und `entra-user:<Objekt-ID>`: Gruppe oder Person aus Entra ID, nur die Objekt-ID (GUID) zählt
- `group:<DN der AD-Gruppe>`, `ou:<DN der OU>`, `user:<Anmeldename>`: lokales Active Directory

Auf Terminalservern helfen Computernamen als Auslöser nicht weiter, dort sind Benutzergruppen besser.

## Auf meinem Notiflag-Server

{server}

## Regeln für dich

1. Gib genau ein JSON-Objekt aus, ohne Kommentare: `{"format": "notiflag-alarm-rules", "version": 1, "rules": [ … ]}`.
2. Erfinde nichts: keine Gruppen, Objekt-IDs, Computernamen oder Benachrichtigungsgruppen, die nicht in meinen Unterlagen oder oben stehen.
3. Ist eine Zuordnung unklar, **frag mich, bevor du die Datei erstellst**. Unklar ist zum Beispiel: wer einen Alarm sehen soll, zu welcher Abteilung ein Raum gehört, oder zwei Gruppen mit ähnlichem Namen.
4. Jede Regel bekommt einen kurzen, eindeutigen Namen (höchstens {max_name} Zeichen), `"enabled": true` und das Schlagwort `ki-import`.
5. Nenne ich Standorte oder Abteilungen, leg die Regeln in Ordner (`folder`, z. B. `Standort Nord/EDV`, höchstens 3 Ebenen). Ordner ändern nichts an der Auswertung: Die Regeln eines Ordners stehen in der Liste zusammen, und es gilt weiter die erste passende Regel von oben.
6. Lass `escalation`, `fallback`, `title` und `message` weg, solange ich nichts dazu sage. Dann gelten die Standardeinstellungen.
7. Nenne mir nach der Datei in einer kurzen Liste, welche Annahmen du getroffen hast und welche Regeln einander verdecken könnten.

## Meine Unterlagen

(hier einfügen)
