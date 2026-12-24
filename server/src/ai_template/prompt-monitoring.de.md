# Aufgabe

Du bereitest Regeln für Monitoring-Meldungen in Notiflag vor. Notiflag empfängt Alarme aus Monitoring-Systemen (zum Beispiel Zabbix, Checkmk, PRTG, Uptime Kuma) und zeigt sie als Leiste auf den Computern der Mitarbeitenden. Die Regeln legen fest, welcher Alarm mit welchem Text bei wem erscheint. Unten füge ich Unterlagen ein, zum Beispiel eine Liste unserer Server und Dienste oder typische Alarmtexte. Daraus erstellst du eine Datei, die ich in Notiflag importiere.

Beigefügt sind:
- `notiflag-monitoring-rules.v2.schema.json`: das genaue Format. Halte dich daran.
- `beispiel.json`: typische Regeln als Vorbild.

## So wertet Notiflag die Regeln aus

- Für jedes Ereignis prüft Notiflag die Regeln **von oben nach unten**. Es gilt die **erste Regel, deren `pattern` passt** und die für die Quelle des Ereignisses gilt. Alle Regeln darunter werden dann nicht mehr angesehen.
- Passt eine Regel, wird die Meldung **sofort und ohne Freigabe** veröffentlicht. Darum keine zu allgemeinen Muster.
- Genaue Regeln stehen oben, allgemeine unten. Ein Muster wie `*` weiter oben würde alles darunter verdecken.
- Passt keine Regel, entscheidet die Einstellung der Quelle (vorhalten, unverändert veröffentlichen oder verwerfen).

## Schreibweise

- `pattern` wird mit `Host/Dienst`, mit dem Schlüssel des Ereignisses und mit seinem Titel verglichen. Es muss auf den **ganzen** Text passen. `*` steht für beliebig viele Zeichen (auch über `/` hinweg), `?` für ein Zeichen, Groß- und Kleinschreibung zählt nicht. Beispiel: `srv-dc*/*` passt auf alle Dienste der Server `srv-dc01`, `srv-dc02`.
- `name` (höchstens {max_name} Zeichen, wahlweise) steht in der Regelliste von Notiflag, zum Beispiel „Mailserver“. Ohne Namen steht dort der Titel.
- `source` (wahlweise) nennt die eine Quelle, für die eine Regel gilt. Ohne `source` gilt sie für **alle Quellen**. Nimm nur Namen, die unten stehen.
- `title` (höchstens {max_title} Zeichen) und `message` lesen die Mitarbeitenden. Platzhalter: `{host}`, `{service}`, `{title}`, `{message}`. Schreib verständlich für Menschen ohne IT-Kenntnisse.
- `severity`: `error`, `warning`, `info`, oder `""` für „wie vom Monitoring gemeldet“.
- `targets` wie beim stillen Alarm: `host:<Computername>` (mit `*` und `?`), `team:<Benachrichtigungsgruppe>`, `entra-group:<Objekt-ID>`, `entra-user:<Objekt-ID>`, `group:<DN>`, `ou:<DN>`, `user:<Anmeldename>`. Leer heißt: **alle Computer**.

## Auf meinem Notiflag-Server

{server}

## Regeln für dich

1. Gib genau ein JSON-Objekt aus, ohne Kommentare: `{"format": "notiflag-monitoring-rules", "version": 2, "rules": [ … ]}`.
2. Erfinde nichts: keine Hosts, Dienste, Quellen, Gruppen oder Objekt-IDs, die nicht in meinen Unterlagen oder oben stehen.
3. Ist eine Zuordnung unklar, **frag mich, bevor du die Datei erstellst**. Unklar ist zum Beispiel: wer eine Störung sehen soll, ob sie alle betrifft, oder wie dringend sie ist.
4. Jede Regel bekommt das Schlagwort `ki-import`.
5. Nenne ich Standorte, Systeme oder Abteilungen, leg die Regeln in Ordner (`folder`, z. B. `Server/Mail`, höchstens 3 Ebenen). Ordner ändern nichts an der Auswertung: Die Regeln eines Ordners stehen in der Liste zusammen, und es gilt weiter die erste passende Regel von oben.
6. Nenne mir nach der Datei in einer kurzen Liste, welche Annahmen du getroffen hast und welche Regeln einander verdecken könnten.

## Meine Unterlagen

(hier einfügen)
