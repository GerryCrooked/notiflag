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

## Erscheinungsbild

**Einstellungen → Erscheinungsbild**:

| Einstellung | Standard | Hinweise |
|---|---|---|
| *Name* | Notiflag | Steht in der Weboberfläche (und beim Dienstleister im Hub). Höchstens 70 Zeichen |
| *Untertitel* | Standardtext der Sprache | Zeile unter dem Namen in der Weboberfläche. Höchstens 140 Zeichen |
| *Farbe* | `#1f3a5f` | Farbe der Seitenleiste in der Weboberfläche |
| *Sprache* | Englisch | Sprache der Weboberfläche und der Standardtexte auf der Leiste (siehe unten) |
| *Logo* | – | PNG, JPEG oder WebP, höchstens 1 MB. *Logo entfernen* setzt es zurück |

## Die Leiste

**Einstellungen → Leiste und Töne**; was mit ° markiert ist, steht unter *Selten gebraucht*:

| Einstellung | Standard | Bereich | Hinweise |
|---|---|---|---|
| *Position* | Oben | Oben, Unten | |
| *Höhe (px)* | 44 | 24–160 | Normale Höhe, wird pro Monitor nach DPI skaliert |
| *Höhe bei neuer Meldung (px)* ° | 88 | Höhe – 300 | Eine neue Meldung erscheint zuerst größer … |
| *Höhe bei neuer Meldung: wie lange (s)* ° | 5 | 0–60 | … und schrumpft nach dieser Zeit |
| *„Behoben“ anzeigen für (s)* | 90 | 0–3600 | So lange bleibt die grüne Leiste „Behoben“ sichtbar |
| *Auf jedem Monitor anzeigen* | an | | Aus = nur auf dem Hauptmonitor |
| *Über Vollbildfenstern sichtbar bleiben* ° | an | | Siehe [Windows-Client](windows-client.md#vollbild-und-remotedesktop) |
| *Wenn eine Remotedesktop-Sitzung einen Monitor ausfüllt* ° | Ausblenden | | Ausblenden, darüber anzeigen oder (experimentell) aus dem Vollbild nehmen |
| *Bezeichnungen vor dem Titel* ° | Standardtext der Sprache | | Das Etikett vor dem Titel pro Art. Leer: „Störung“, „Einschränkung“, „Hinweis“, „Behoben“, „Stiller Alarm“ in der Serversprache |

Die Vorschau unter **Meldungen → Von Hand melden** zeigt, wie die Leiste mit diesen Einstellungen aussieht.

Leere Bezeichnungen folgen der eingestellten Sprache. Installationen bis 0.7 hatten die englischen Begriffe fest
gespeichert; unveränderte Werte werden beim Update geleert und folgen danach ebenfalls der Sprache.

## Server nicht erreichbar

Ohne diese Einstellung zeigen Clients, die den Server nicht mehr erreichen, weiter den zuletzt bekannten Stand – und
sonst nichts; `server unreachable` steht dann nur im [Client-Log](windows-client.md#log). Unter **Einstellungen →
Server nicht erreichbar** legst du fest, dass sie nach einer Weile eine eigene Meldung zeigen. Die Seite folgt dem
Ablauf am Computer: *Wann melden?*, *Was prüft der Computer dann?*, *Wer sieht was?*

| Einstellung | Standard | Bereich | Hinweise |
|---|---|---|---|
| *Meldung anzeigen, wenn der Server nicht erreichbar ist* | aus | | Aus = alles wie bisher. Die Felder darunter sind dann ausgegraut |
| *Auslösen nach* | 3 Minuten | 1–60 Minuten oder 2–100 fehlgeschlagene Verbindungsversuche | Werte außerhalb begrenzt der Server |
| *Art der Meldung* | Einschränkung | Hinweis, Einschränkung, Störung | Farbe und Bezeichnung wie bei normalen Meldungen |
| *Ziel hinzufügen* | keine Prüfziele | bis zu 5, je lokal oder extern | siehe [Ursache erkennen](#ursache-erkennen) |
| *Benutzer dürfen die Meldung ausblenden* | an | | Siehe [Laptops und unterwegs](#laptops-und-unterwegs) |
| *Unterwegs nichts anzeigen* | an | | Siehe [Laptops und unterwegs](#laptops-und-unterwegs) |
| *Meldung bei dieser Ursache anzeigen* | an, je Ursache | | Aus = bei dieser Ursache bleibt die Leiste, wie sie ist |
| *Titel und Text je Ursache* | Standardtexte, siehe unten | Titel bis 120, Text bis 1500 Zeichen | Leer: Standardtext der Serversprache. `{since}` wird zur Uhrzeit (HH:MM) des ersten fehlgeschlagenen Versuchs |

Unter *Wer sieht was?* wählst du eine Ursache; daneben stehen ihre Texte, darunter die Vorschau der Leiste. Die Art der Meldung
gilt für alle Ursachen gemeinsam.

So verhält sich der Client:

- **Minuten** zählen ab dem ersten fehlgeschlagenen Versuch. Hat der Client den Server seit seinem Start noch nie
  erreicht (Neustart oder Anmeldung, während der Server weg ist), zählen sie ab dem Start des Clients.
- **Die Meldung kommt etwas später als eingestellt.** Eine laufende Anfrage an den Server bricht erst nach bis zu
  45 Sekunden ab; erst dann bemerkt der Client den Ausfall und zählt los. Mit *1 Minute* erscheint die Meldung also
  nach etwa 1 bis 2 Minuten. Das gilt für Minuten und Versuche.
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

### Laptops und unterwegs

Ab 0.13.1 (Server und Client). Ein Laptop im Flugmodus oder im Homeoffice erreicht den Server nicht, und trotzdem ist
nichts kaputt. Damit die Meldung dann nicht stört:

- **Unterwegs nichts anzeigen:** Der Client merkt sich die Netze, über die er den Server erreicht hat (Adresse des
  Gateways und DNS-Suffix, dazu die Hardware-Adresse des Gateways, wenn Windows sie kennt; bei einem VPN ohne Gateway
  der Adapter). Ist er in keinem davon – zu Hause ohne VPN, im Hotel, am Handy-Hotspot –, zeigt er nichts und fragt
  auch keine Prüfziele. Mit VPN zählt das VPN und nicht das Heimnetz: Trennt der Benutzer es, ist er einfach unterwegs.
- **Kein Netzwerk** zeigt er nur, wenn beim letzten Kontakt ein Netzwerkkabel steckte und der Computer nicht im
  Akkubetrieb läuft. Sonst sind Flugmodus oder Weggehen wahrscheinlicher als eine Störung. Computer, die nur WLAN
  nutzen, zeigen „Kein Netzwerk“ deshalb nie. Willst du das, schalte *Unterwegs nichts anzeigen* aus.
- **Zurück in einem bekannten Netz** fragt er zuerst den Server. Erst wenn der nicht antwortet, kommt die Meldung.
- **Ausblenden:** Rechts in der Meldung steht „× Ausblenden“. Ein Klick nimmt sie auf allen Monitoren weg, bis der
  Server wieder antwortet; beim nächsten Ausfall erscheint sie wieder. Andere Meldungen lassen sich nicht ausblenden.

Ist der Server auch aus dem Internet erreichbar, kennt der Client nach dem ersten Kontakt auch das Heimnetz. Fällt dort
das Internet aus, zeigt er also eine Meldung; mit lokalen Prüfzielen heißt sie „Netzwerkstörung“, weil er diese von zu
Hause nie erreicht. Hat der Client den Server seit der Umstellung noch nie erreicht, kennt er kein Netz und zeigt die
Meldung überall.

### Ursache erkennen

Ist die Schwelle erreicht, sucht **jeder Computer aus seiner eigenen Sicht** nach der Ursache und zeigt die passende
Meldung. Fällt zum Beispiel der Switch einer Abteilung aus, erreichen nur deren Computer ihre lokalen Prüfziele
nicht – nur dort erscheint „Netzwerkstörung“; alle anderen Computer erreichen den Server weiter und zeigen gar nichts.
Der Server ist dafür nicht nötig.

Dafür trägst du bis zu 5 **Prüfziele** ein, jeweils mit einem Namen für das Log und der Art **lokal** (im eigenen
Netz: Domain-Controller, Fileserver) oder **extern** (außerhalb: ein DNS-Server im Internet, eine Website). Unter den
Zielen steht, welche Ursachen sich damit noch nicht erkennen lassen:

- `host:port` für eine TCP-Verbindung, z. B. `dc01.firma.local:445` oder `8.8.8.8:443`
- eine Webadresse, z. B. `https://notiflag.de`. Jede Antwort zählt als erreichbar, auch 4xx und 5xx; nur
  Zeitüberschreitung, DNS- oder Verbindungsfehler zählen als nicht erreichbar.

Am besten mindestens ein lokales und ein externes Ziel. **Für die DNS-Erkennung muss mindestens ein Ziel eine
IP-Adresse statt eines Namens haben**, z. B. `8.8.8.8:443` (extern) oder die IP-Adresse des Domain-Controllers
(lokal). Fehlt so ein Ziel, behauptet der Client nie ein DNS-Problem.

Nimm für externe Ziele Port 443 und nicht 53: Viele Firmennetze sperren DNS-Anfragen nach außen, das Ziel wäre dann nie
erreichbar. Ein lokales Ziel muss aus allen Netzen erreichbar sein, in denen Clients stehen, auch aus dem WLAN. Ein
Beispiel:

| Name | Ziel | Art |
|---|---|---|
| Domain-Controller | `192.168.1.10:445` | lokal |
| Google DNS | `8.8.8.8:443` | extern |
| Notiflag-Website | `https://notiflag.de` | extern |

Voreingestellt ist kein Ziel. Die Computer rufen die eingetragenen Ziele nur auf, während der Server nicht erreichbar
ist; der Betreiber eines externen Ziels sieht dabei wie bei jedem Aufruf die öffentliche IP-Adresse eures Netzes.

Der Client geht die Ursachen in dieser Reihenfolge durch; die erste, die zutrifft, gilt:

| # | Ursache | Woran der Client sie erkennt | Wer die Meldung sieht | Standardtext |
|---|---|---|---|---|
| 1 | **Kein Netzwerk** | Windows hat keinen aktiven Netzwerkadapter mit einer IP-Adresse (Loopback und 169.254.x.x zählen nicht). Wird immer geprüft, auch ohne Prüfziele, und kostet keinen Netzverkehr; die Prüfziele werden dann nicht gefragt | alle | „Dieser PC hat keine Netzwerkverbindung. Bitte Kabel oder WLAN prüfen. Wenn das nicht hilft, bitte bei der IT melden.“ |
| 2 | **Namensauflösung (DNS)** | mindestens ein Ziel mit IP-Adresse ist erreichbar, und mindestens ein Ziel mit Namen scheitert schon an der Namensauflösung. Wird ein Name aufgelöst und das Ziel antwortet nicht, ist das kein DNS-Problem | alle | „Die Namensauflösung (DNS) ist gestört. Einige Dienste sind gerade nicht erreichbar.“ |
| 3 | **Lokales Netzwerk** | mindestens ein lokales Ziel ist nicht erreichbar | alle | „Netzwerkstörung in diesem Bereich. Einige Systeme sind gerade nicht erreichbar.“ |
| 4 | **Internet** | alle lokalen Ziele sind erreichbar, aber **kein** externes. Antwortet nur ein Teil der externen Ziele nicht, ist das keine Internetstörung (Clients vor 0.13.2: schon ein externes Ziel ohne Antwort genügt) | alle | „Das Internet ist gestört. Interne Systeme laufen weiter.“ |
| 5 | **Nur der Server** | alle lokalen Ziele sind erreichbar und, falls eingetragen, mindestens ein externes | **nur** die Admin-Empfänger; alle anderen sehen nichts Neues | „Das Netzwerk läuft, aber der Notiflag-Server antwortet seit {since} nicht. Bitte den Server prüfen.“ |
| – | **Unbekannt** | keine Prüfziele eingetragen, und Windows hat ein Netzwerk | alle | „Die Verbindung zum Statusserver ist unterbrochen. Neue Meldungen kommen gerade nicht an.“ |

Kein Standardtext sagt „Die IT ist informiert“: Ein einzelner PC ohne Netz ist für die IT neu. Ergänze das in deinen
Texten nur, wenn dein Monitoring es wirklich sicherstellt.

Der Client prüft alle Ziele gleichzeitig, je 3 Sekunden lang, und wiederholt das höchstens alle 30 Sekunden, solange
der Server weg ist. Ändert sich die Ursache, wechselt die Meldung beim nächsten Durchlauf, und im
[Client-Log](windows-client.md#log) steht eine Zeile mit der Ursache und dem Ergebnis jedes Ziels, z. B.
`cause: internet (DC (local): reachable, Web (external): not reachable)`. Kommt der Server zurück, verschwinden die
Meldungen sofort. Bis die erste Prüfung fertig ist (gut 3 Sekunden), zeigt der Client noch nichts.

Kommt das Netz zurück, antworten die Prüfziele oft schon, bevor der Client den Server wieder fragt: Er wartet nach
jedem Fehlversuch länger, bis zu 60 Sekunden. Deshalb fragt er den Server **sofort** neu, sobald eine Netzursache
(kein Netzwerk, DNS, lokales Netzwerk, Internet) wegfällt oder nur noch der Server bleibt; im Log steht dann
`trying the server again now`. Die Meldung **Nur der Server** erscheint erst, wenn auch dieser Versuch scheitert. So
bekommt das Admin-Team nach einem Netzausfall keinen kurzen Fehlalarm, und die Meldung verschwindet schneller.

Bei **Kein Netzwerk** achtet der Client außerdem jede Sekunde darauf, ob Windows wieder ein Netz hat, und fragt den
Server dann sofort (`network is back, trying the server again now`). Das kostet keinen Netzverkehr. Klappt der Versuch
noch nicht, bleibt die Meldung bis zum nächsten Durchlauf stehen.

Eine bestehende Verbindung zum Server läuft weiter, auch wenn danach DNS oder eine Firewall-Regel ausfällt. Ein
DNS-Ausfall fällt dem Client deshalb erst auf, wenn er eine neue Verbindung aufbauen muss, zum Beispiel nach einem
Neustart oder wenn der Server die Verbindung schließt. Das ist gewollt: Solange der Server erreichbar ist, gibt es
keine Störung zu melden.

**Admin-Empfänger** wählst du wie die Empfänger einer Meldung: Computer, AD-Benutzer, -Gruppen und OUs, Entra ID,
Benachrichtigungsgruppen. Der Server entscheidet für jeden Computer und Benutzer selbst, ob er dazugehört, und
schickt ihm nur dieses Ja oder Nein mit *Titel* und *Text* dieser Ursache. Gruppen werden also nicht auf den
Computern aufgelöst, und kein Computer bekommt eine Liste von Personen. Weil der Client die Antwort in `offline.json`
speichert, gilt sie auch nach einem Neustart ohne Server. Ändert sich eine Gruppe, gilt das ab der nächsten Antwort
des Servers.

Ist kein Admin-Empfänger gewählt, erfährt **niemand**, dass nur der Server ausgefallen ist – anders als bei einer
Meldung heißt eine leere Auswahl hier nicht „Alle“. Die Einstellungen warnen dann direkt am Feld.

Einen Webhook an das Admin-Team, vom Client ausgelöst, gibt es bewusst nicht: Seine Adresse müsste auf jedem Computer
für jeden Benutzer lesbar liegen und ließe sich missbrauchen. Überwache den Server zusätzlich mit deinem Monitoring
(`GET /health`) – die Clients merken einen Ausfall nur, solange sie laufen. Welche Computer sich nicht mehr beim
Server melden, siehst du in der [Übersicht unter Computer](windows-client.md#computer-die-sich-nicht-mehr-melden).

## Töne

**Einstellungen → Leiste und Töne**: Für jede Art – stiller Alarm, Störung, Einschränkung, Hinweis, Behoben – wählst du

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

*Einstellungen → Erscheinungsbild → Sprache* legt die Sprache der Weboberfläche **und** aller Standardtexte auf den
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

Der Bereich **Sprachen** unter *Einstellungen → Erscheinungsbild → Selten gebraucht* listet alle Sprachen und wie viele Texte noch fehlen.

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
