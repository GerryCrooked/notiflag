---
id: silent-alarm
title: Stiller Alarm
seo_title: Stiller Alarm: per Tastenkürzel unauffällig Hilfe holen
description: Mit einer Tastenkombination unauffällig Hilfe holen, etwa am Empfang, in Praxen und Kanzleien – einrichten, testen, Grenzen und Datenschutz.
lang: de
slug: stiller-alarm
order: 9
---

# Stiller Alarm

Ein Anwender drückt an seinem Computer eine Tastenkombination, zum Beispiel `Strg+Alt+Umschalt+H` (gleich `AltGr+Umschalt+H`). Sofort sehen die
gewählten Empfänger eine violette Meldung wie „Stiller Alarm von anna an PC-EMPFANG-01“. Am auslösenden Computer
erscheint **nichts** – keine Bestätigung, kein Ton, auch nicht in der eigenen Leiste.

Gedacht für Empfang, Schalter, Praxen, Kanzleien und alle, die unauffällig Hilfe holen müssen.

> **Kein Notrufsystem.** Der stille Alarm hängt am Netz, am Server und daran, dass jemand auf einen Bildschirm
> schaut. Es gibt keine Rückmeldung an die auslösende Person. Behalte eure regulären Notfallabläufe und vereinbart,
> was ein Alarm bedeutet und wer nachsieht.

## Einschalten

**Einstellungen → Stiller Alarm**:

| Einstellung | Standard | Hinweise |
|---|---|---|
| *Stillen Alarm auf allen Computern erlauben* | aus | Schaltet die Tastenkombination auf allen Clients ein; aus = sie wird innerhalb von Sekunden wieder entfernt |
| *Tastenkombination* | `Ctrl+Alt+Shift+H` | Strg, Alt, Umschalt oder Win plus eine Funktionstaste, oder zwei bis drei davon plus ein Zeichen. `AltGr` wird als `Ctrl+Alt` verstanden. Strg+Alt plus Zeichen allein wird abgelehnt (das ist AltGr und tippt `@`, `€` …). Bis 0.6 war `Ctrl+Shift+F12` Standard; gespeicherte Einstellungen behalten ihre Kombination |
| *Zweimal drücken* | aus | Die Kombination muss innerhalb von 3 Sekunden zweimal gedrückt werden; gegen versehentliches Auslösen. Clients vor 0.7 lösen weiter beim ersten Drücken aus |
| *Wiederholungen ignorieren für (s)* | 300 | Gezählt ab dem Auslösen: So lange ignoriert Notiflag weitere Alarme derselben Sitzung. Steht unter *Selten gebraucht* |
| *Beenden nach (min, 0 = bei Erledigt)* | 0 | 0 = der Alarm bleibt, bis jemand ihn entwarnt. Steht unter *Selten gebraucht* |

## Wer den Alarm bekommt

**Regeln → Stiller Alarm → Für alle anderen** (letzte Zeile der Liste): Empfänger, Ersatz, Stufen und Meldungstext für
jeden Alarm, auf den keine [Regel](#regeln-andere-empfänger-je-nach-auslöser) passt. Voreingestellt sind *Alle*; am besten
wählst du eine [Benachrichtigungsgruppe](empfaenger.md#benachrichtigungsgruppen) wie *Empfang und Haustechnik*.

Unter **Meldungstext** stehen *Titel* und *Nachricht*. `{user}` und `{computer}` werden ersetzt. Leer gilt der Standardtext
der eingestellten Sprache, auf Deutsch „Stiller Alarm von {user} an {computer}“ und „Bitte sofort nachsehen.“

**So läuft dieser Alarm ab** beschreibt in Worten, was mit den gewählten Werten passiert: wer ihn sofort bekommt, wer wann
dazukommt und wann er an alle geht.

### Wenn keiner der Empfänger online ist

*Wenn keiner der Empfänger online ist* legt fest, was passiert, wenn beim Auslösen – oder später, solange der Alarm
offen ist – kein Computer der Empfänger erreichbar ist (der Client hat sich in den letzten 90 Sekunden nicht
gemeldet):

| Auswahl | Wirkung |
|---|---|
| *An alle Computer* (Standard) | Der Alarm geht zusätzlich an alle Computer |
| *An Ersatzempfänger* | Der Alarm geht zusätzlich an die gewählten Ersatzempfänger, z. B. eine Gruppe *Haustechnik* |
| *Nur markieren* | Der Alarm wird nur markiert |

Sieht den Alarm danach immer noch niemand, steht unter **Meldungen** beim Alarm „Niemand, der online ist, sieht
diesen Alarm!“, das Server-Log enthält `NOBODY online would see it`, und ein verbundener Dienstleister sieht es im
Hub.

### Eskalation

Solange sich niemand kümmert, kann der Alarm stufenweise weitere Empfänger erreichen. Unter *Wenn niemand
reagiert* fügst du mit **+ Stufe hinzufügen** bis zu zehn Stufen hinzu, je mit Minuten (ab dem
Auslösen) und Empfängern oder *an alle Computer*. Beispiel:

| Stufe | Nach | An |
|---|---|---|
| 1 | 2 min | Gruppe *Haustechnik* |
| 2 | 5 min | Gruppe *Leitung* |
| 3 | 10 min | alle Computer |

Sobald jemand **Ich kümmere mich** bestätigt, endet die Eskalation. Erreichte Stufen stehen unter
**Meldungen** beim Alarm.

### Regeln: andere Empfänger je nach Auslöser

Ab Version 0.10.0. Unter **Regeln → Stiller Alarm → Neue Regel** legst du fest, dass ein Alarm
je nach auslösender Person an andere Empfänger geht – zum Beispiel aus der Personalabteilung nur an die
Geschäftsleitung.

| Feld | Bedeutung |
|---|---|
| *Wer löst aus?* | Entra-Gruppen und -Benutzer, AD-Gruppen, OUs, Benutzer, Benachrichtigungsgruppen, Computer oder Computer-Muster. Es reicht, wenn **eines** davon passt |
| *Wer bekommt ihn sofort?* | Wer den Alarm sieht. Eine neue Regel hat noch keine Empfänger: Wähle welche oder bewusst *Alle* |
| *Wenn keiner der Empfänger online ist*, *Wenn niemand reagiert* | *Wie „Für alle anderen“* oder eigene Werte für diese Regel |
| *Meldungstext* | Leer = Texte von *Für alle anderen* |
| *Aktiv* | Ausgeschaltet bleibt die Regel stehen, greift aber nicht |

- Es gilt die **erste passende** eingeschaltete Regel von oben nach unten; die Reihenfolge änderst du mit **↑ Hoch** und **↓ Runter** an der
  gewählten Regel. Passt keine, gilt *Für alle anderen*. Höchstens 5000 Regeln; Schlagwörter und ein Filter halten große Listen
  übersichtlich, und Regeln lassen sich [als JSON exportieren und importieren](regeln-import-export.md) (ab 0.11.0). Eine Regel hinter einer weiter gefassten ist
  mit [*Greift nie*](regeln-import-export.md#regeln-die-nie-greifen) markiert.
- **Empfohlen: Benutzergruppen.** Computernamen helfen auf Terminalservern nicht, dort meldet der Client den Namen des
  Servers.
- Ein offener Alarm behält die Empfänger, Eskalation und Ersatzempfänger, mit denen er ausgelöst wurde – auch wenn du die
  Regel danach änderst oder löschst. Wer zu einer Gruppe gehört, wird dagegen laufend neu bestimmt.
- Unter **Meldungen** steht bei jedem Alarm, welche Regel gegriffen hat.
- Tastenkombination, Sperrzeit, Grenzen und „Ich kümmere mich“ gelten für alle Alarme gleich.
- Eine Benachrichtigungsgruppe, die der stille Alarm, eine seiner Regeln oder eine Monitoring-Regel verwendet, lässt
  sich nicht löschen. Beim Umbenennen ziehen die Regeln mit.
- **Entra-Gruppen als Auslöser** brauchen ein geprüftes Entra-Konto. Clients ab 0.10.0 schicken es beim Auslösen mit; bei
  älteren zählt das zuletzt geprüfte Konto desselben Benutzers an diesem Computer. Lässt es sich nicht prüfen, passt die
  Regel nicht und die nächste passende oder *Für alle anderen* gilt: Der Alarm geht **immer** raus.

> **Vertrauliche Alarme:** Auch mit Regel kann ein Alarm an **alle** Computer gehen – wenn nach „Ich kümmere mich“ fünf
> Minuten lang keine Entwarnung kommt, und bei der Einstellung *An alle Computer*, wenn keiner der Empfänger
> online ist. Letzteres ist der Standard; wähle für solche Regeln eigene Ersatzempfänger oder *Nur markieren*.
> Unter *So läuft dieser Alarm ab* steht, ob der Alarm im gewählten Kreis bleibt.

**Welche Regel greift?** Computer und Benutzer eintragen und **Prüfen**: Notiflag zeigt Regel, Empfänger, Eskalation und
Ersatzempfänger, ohne etwas zu senden. Ohne Benutzer zählt, wer zuletzt an dem Computer angemeldet war. Geprüft wird der
gespeicherte Stand. **Probealarm auslösen** daneben schickt einen [Probealarm](#testen) von dort.

Zusätzlich lassen sich unter *Einstellungen → Leiste und Töne* ein eigener Ton und unter *Bezeichnungen vor dem Titel* ein eigenes Etikett für
den stillen Alarm festlegen.

**Tastenkombination wählen:** Sie muss Strg, Alt oder Win enthalten, bei einem Zeichen zwei Zusatztasten – so
bleiben normales Tippen und Kürzel wie Strg+C frei. Wähle eine Kombination, die niemand versehentlich drückt und
kein anderes Programm belegt. Zeichen wie `Ü` gibt es nur auf passenden Tastaturlayouts.

## Was die Empfänger sehen

- Eine **violette** Meldung mit eigenem Etikett.
- Sie bleibt sichtbar: Gibt es gleichzeitig andere Meldungen, behält der Alarm das linke Feld der Leiste (40 %),
  die anderen wechseln rechts.
- Sie erscheint auch über Vollbildfenstern und über einer Remotedesktop-Sitzung im Modus *Ausblenden*.
- Anwender können sie nicht wegklicken. Sie endet, wenn ein Admin sie unter **Meldungen** entwarnt, der
  Dienstleister sie im Hub beendet oder die eingestellte Zeit abläuft. Danach zeigt die Leiste kurz grün
  **Entwarnung** (Windows-Client ab 0.11.0; ältere zeigen „Behoben“).

## Ich kümmere mich

Ein Empfänger klickt auf den violetten Alarm in seiner Leiste (der Mauszeiger wird dort zur Hand) und bestätigt
„Kümmerst du dich um diesen Alarm?“. Danach sehen alle Empfänger den Alarm in ruhigerem Violett mit
„maier (PC-HAUS-01) kümmert sich“ vorne. Wer zuerst bestätigt, übernimmt; der Alarm bleibt sichtbar, bis jemand
ihn entwarnt. Wer ihn ausgelöst hat, sieht davon nichts.

Zwei Minuten nach der Übernahme zeigt die Leiste **nur bei dem, der übernommen hat**, „Klicken: Entwarnung senden“.
Ein Klick und die Bestätigung beenden den Alarm für alle – wer vor Ort war, kann also selbst Entwarnung geben.
Kommt **fünf Minuten** nach der Übernahme keine Entwarnung, verfällt die Übernahme: Der Alarm geht wieder in
kräftigem Violett an **alle** Computer und kann neu übernommen werden. Unter **Meldungen** steht dann
„keine Entwarnung nach der Übernahme – wieder an alle geschickt“.

Die Texte dazu („Klicken: Ich kümmere mich“, „{user} kümmert sich“, „Klicken: Entwarnung senden“ und die beiden
Fragen) lassen sich unter **Einstellungen → Stiller Alarm → Selten gebraucht** frei wählen,
zum Beispiel „Klicken: COMING!!!“. Leer bleibt der Standardtext in der Serversprache.

Admins übernehmen ganz oben unter **Meldungen** mit **Ich kümmere mich**; der Dienstleister sieht im Hub, wer
übernommen hat. Clients vor 0.7 zeigen den Alarm weiter ohne Übernahme.

## Testen

**Probealarme** laufen durch alles – Empfänger, „Ich kümmere mich“, Ersatzempfänger, Eskalation –, tragen aber
„PROBEALARM –“ (in der eingestellten Sprache) im Titel, zählen im Hub nicht als Alarm und halten nie einen echten Alarm auf (ein offener
Probealarm vom selben Computer wird bei einem echten Alarm beendet; Sperrzeit und Grenze zählen Probealarme nicht).
Unter **Einstellungen → Stiller Alarm → Selten gebraucht**:

- **Probealarm auslösen** (auch unter **Regeln → Stiller Alarm**): Notiflag fragt vorher nach und nennt die Empfänger, denn der
  Probealarm geht an echte Leute. Er läuft, als käme er von einem gewählten Computer (der Client muss dort laufen). Für die
  [Regeln](#regeln-andere-empfänger-je-nach-auslöser) zählt, wer dort zuletzt angemeldet war – nicht du; unter **Meldungen** steht „geprüft als …“.
- **Übung: Probemodus für 60 Minuten**: Jeder Alarm über die Tastenkombination ist in dieser Zeit ein Probealarm –
  zum Üben mit der echten Tastenkombination. **Probemodus beenden** schaltet vorher zurück.

Ohne Probealarm:


1. Einschalten, Empfänger = eine Testgruppe mit deinem eigenen PC (nicht dem, an dem du drückst).
2. An einem zweiten PC die Kombination drücken. Dort erscheint nichts.
3. Dein PC zeigt die violette Meldung; ganz oben unter **Meldungen** steht sie mit Herkunft *stiller Alarm*.
4. **Entwarnen**.

Funktioniert die Kombination an einem PC nicht, steht der Grund in `%LOCALAPPDATA%\Notiflag\client.log` (zum
Beispiel: schon von einem anderen Programm belegt, oder das Zeichen fehlt im Tastaturlayout).

## Grenzen gegen Fehlalarme und Fluten

- Solange ein Alarm einer Sitzung offen ist, ändert erneutes Drücken dort nichts.
- Der Client ignoriert ein zweites Drücken innerhalb von 10 Sekunden.
- Ab dem Auslösen ignoriert der Server weitere Alarme derselben Sitzung für die eingestellte Sperrzeit
  (Standard 5 Minuten), auch wenn der erste schon beendet ist. Für Probealarme gilt die Sperrzeit ab 0.14 nicht.
- Höchstens 5 Alarme pro 10 Minuten pro Server; weitere werden abgelehnt und protokolliert.
- Ist der Server nicht erreichbar, versucht der Client es etwa eine Minute lang.

## Besonderheiten

- **Remotedesktop im Vollbild:** Tasten gehen an die Remotesitzung. Ist der Client auf dem Terminalserver
  installiert, löst er dort aus.
- **Wo ist die Person?** Löst sie in einer Remotedesktop-Sitzung aus, nennt der Alarm ab 0.14 das Gerät **davor**, denn dort
  wird Hilfe gebraucht: „LAPTOP-7 (über TS-01)“. Den Namen meldet Windows. Ist er nicht bekannt (manche Zugänge über den
  Browser) oder ist der Client älter, steht dort nur der Terminalserver.
- **Der eigene Bildschirm bleibt still**, ab 0.14 auch das Gerät vor der Sitzung. Fängt das Gerät die Tastenkombination selbst
  ab, bleibt umgekehrt die Terminalserver-Sitzung desselben Benutzers still. Grenze: Ist er dort mit einem anderen Konto
  angemeldet und dieses Konto Empfänger, sieht er den Alarm in der Sitzung.
- **Terminalserver:** Sind mehrere Benutzer gleichzeitig an einem Computer angemeldet, bleibt der Alarm nur bei der
  auslösenden Person unsichtbar, und zwar auf allen ihren Geräten. Kollegen auf demselben Server sehen ihn, wenn sie
  Empfänger sind. Bis 0.9 sah ihn niemand auf diesem Server.
- **Sammelkonten:** Arbeiten auf einem Terminalserver mehrere Personen mit demselben Benutzernamen, sind sie für Notiflag
  eine Person und sehen die Alarme der anderen nicht. Gib dort jedem ein eigenes Konto.
- **Ältere Clients** zeigen Alarme in der Farbe einer Störung und lassen sie mit anderen Meldungen wechseln.
- **Dienstleister mit Hub:** Der Dienstleister sieht aktive Alarme mit Titel, Kennung und Uhrzeit und kann sie
  beenden – unabhängig von der Einstellung für seine Meldungen. Regeln und ihre Empfänger sieht er nicht.

## Datenschutz und Nachweise

- Jeder Alarm ist eine Meldung mit der Herkunft `alarm:<benutzer>@<computer>` und bleibt wie andere Meldungen
  `RETENTION_DAYS` Tage gespeichert.
- Jede angenommene, wiederholte, begrenzte oder abgelehnte Auslösung steht im Server-Log mit Benutzer, Computer
  und Absenderadresse (`X-Forwarded-For` des Reverse-Proxys).
- Benutzer- und Computername meldet der Client selbst; sie sind nicht kryptografisch geprüft. Der Server nimmt nur
  Computer an, die sich in den letzten 30 Tagen gemeldet haben.
- Der Titel enthält meist den Benutzernamen. Informiere die Anwender, bevor du den stillen Alarm einschaltest, und
  binde – wo vorhanden – Datenschutzbeauftragte und Betriebsrat ein.

Mehr zum Sicherheitsmodell: [Sicherheit und Datenschutz](sicherheit-und-datenschutz.md).
