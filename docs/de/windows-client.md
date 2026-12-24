---
id: client
title: Windows-Client
seo_title: Windows-Client installieren und verteilen – Notiflag Doku
description: Den Notiflag-Client per MSI, GPO, Intune oder Skript verteilen, und wie er sich auf dem Desktop, bei Vollbild und auf Terminalservern verhält.
lang: de
slug: windows-client
order: 5
---

# Windows-Client

Der Client ist ein einzelnes kleines Programm (`notiflag-client.exe`), das in jeder Benutzersitzung läuft. Kein
Dienst, keine Adminrechte, keine Laufzeitumgebung. Er läuft auf Windows 10 und 11 und auf Terminalservern
(Remote Desktop Session Host).

## Verteilen mit der MSI (empfohlen)

Die MSI ist ein einziges, allgemeines Paket für alle Computer. Serveradresse und Client-Token werden als
Parameter übergeben und für spätere Updates gespeichert:

```bat
msiexec /i Notiflag.msi SERVERURL=https://status.example.com CLIENTTOKEN=<CLIENT_TOKEN> /qn
msiexec /x Notiflag.msi /qn
```

Die MSI

- installiert pro Computer nach `C:\Program Files\Notiflag`,
- trägt den Autostart für alle Benutzer ein (`HKLM\…\Run`),
- speichert Adresse und Token unter `HKLM\Software\Notiflag`,
- beendet einen laufenden Client, bevor sie ihn ersetzt, und aktualisiert ältere Versionen an Ort und Stelle,
- startet den Client danach in jeder angemeldeten Sitzung wieder (einmalige geplante Aufgabe für die Gruppe
  Benutzer, wird sofort wieder gelöscht; abschaltbar mit `NOSTART=1`).

Sonst startet der Client bei der nächsten Anmeldung jedes Benutzers. Ein erneuter Aufruf mit anderer `SERVERURL` oder
`CLIENTTOKEN` stellt den Computer um; ein laufender Client übernimmt die neuen Werte innerhalb einer halben
Minute. Ohne Parameter bleiben die gespeicherten Werte.

### Woher bekomme ich die MSI?

In der Weboberfläche unter **Computer → Installieren** wählst du, wie du verteilst: Softwareverteilung, Gruppenrichtlinie
oder einzelner Computer. Danach stehen dort:

- **Paket für diesen Server herunterladen**: ZIP mit der unveränderten `Notiflag.msi` sowie `install.cmd` und
  `uninstall.cmd`, ausgefüllt mit Adresse und Client-Token dieses Servers.
- **Nur den Installer (Notiflag.msi)**: die MSI allein.
- **Transformationsdatei (Notiflag.mst)**, bei *Gruppenrichtlinie*: Adresse und Client-Token dieses Servers als fertige
  MST. Sie liegt auch im ZIP. Gibt es ab Version 0.8.0.
- Die fertigen Befehle. Der Client-Token ist darin verdeckt; **Kopieren** nimmt ihn mit.

Das veröffentlichte Server-Image enthält die MSI. Bei einem selbst gebauten Server siehe [Client
bauen](#client-bauen).

### Gruppenrichtlinie (GPO)

Die GPO-Softwareinstallation kann einer MSI keine Parameter übergeben. Dafür gibt es die fertige MST:

1. `Notiflag.msi` und `Notiflag.mst` aus dem Paket auf eine Freigabe legen, die Computerkonten lesen dürfen.
2. In der Gruppenrichtlinie: *Computerkonfiguration → Richtlinien → Softwareeinstellungen → Softwareinstallation → Neu →
   Paket*. Die MSI über den Netzwerkpfad wählen (`\\server\freigabe\…`) und als Methode **Erweitert** nehmen.
3. Auf der Registerkarte **Änderungen** die `Notiflag.mst` hinzufügen und **erst dann** mit OK bestätigen. Nachträglich
   lässt sich keine MST ergänzen.
4. Der Computer installiert beim nächsten Start.

Dieselbe MST passt zu jeder Version der MSI. Nur wenn sich Adresse oder Client-Token ändern, brauchst du eine neue. Sie
enthält den Client-Token und gehört deshalb nur auf interne Freigaben.

**Alternative Startskript** (*Computerkonfiguration → Richtlinien → Windows-Einstellungen → Skripts → Starten*):
`install.cmd` mit der MSI im selben Ordner eintragen. Der Computer installiert oder aktualisiert beim Start; ein erneuter
Lauf schadet nicht.

### Erst installieren, Werte später setzen

Ohne Adresse und Token bricht die MSI ab, damit ein vergessener Parameter auffällt. Mit `UNCONFIGURED=1` installiert sie
trotzdem (ab Version 0.8.0):

```bat
msiexec /i Notiflag.msi UNCONFIGURED=1 /qn
```

Der Client zeigt dann nichts an und wartet. Sobald unter `HKLM\Software\Notiflag` die Zeichenfolgen `ServerUrl` und
`ClientToken` stehen, etwa per Gruppenrichtlinie (*Einstellungen → Windows-Einstellungen → Registrierung*), verbindet er
sich innerhalb einer halben Minute.

### Intune, SCCM, Ivanti, Chocolatey und andere

Schritt für Schritt: [Softwareverteilung](softwareverteilung.md). Dort stehen auch Erkennung, Rückgabewerte und Updates.

**In Intune** als Win32-App verteilen, nicht als branchenspezifische App (LOB): Dort erlaubt Microsoft nur ein
Befehlszeilenargument, Notiflag braucht Adresse und Token.

## Verteilen mit dem Skript

Für einen schnellen Test mit der reinen EXE:

```powershell
.\scripts\install-client.ps1 -ExePath .\notiflag-client.exe -ServerUrl https://status.example.com -Token '<CLIENT_TOKEN>'
```

Das Skript kopiert die EXE nach `%ProgramFiles%\Notiflag`, schreibt `%ProgramData%\Notiflag\client.json` und
trägt den Autostart ein. Es kann als SYSTEM aus einer Softwareverteilung laufen. `scripts\uninstall-client.ps1`
entfernt alles wieder.

`client.json`:

```json
{ "server_url": "https://status.example.com", "client_token": "<CLIENT_TOKEN>" }
```

Reihenfolge der Konfiguration: Werte der MSI (Registry) → `%ProgramData%\Notiflag\client.json` → `client.json`
neben der EXE (praktisch zum Testen).

## Was die Anwender sehen

- **Die Leiste** sitzt oben oder unten am Bildschirm als echte Desktop-Leiste (AppBar): maximierte Fenster rücken
  zur Seite, statt verdeckt zu werden. Neue Meldungen erscheinen kurz höher und schrumpfen dann auf die normale
  Höhe.
- **Inhalt**: `Bezeichnung: Titel – Nachricht` in weißer Schrift, zum Beispiel „Störung: E-Mail ist gestört – Wir
  arbeiten daran.“
- **Farben**: Rot = Störung, Orange = Einschränkung, Blau = Hinweis, Grün = Behoben, Violett = stiller Alarm.
- **Mehrere Meldungen** wechseln sich alle 7 Sekunden ab, Störungen zuerst. Ein aktiver stiller Alarm behält das
  linke Feld (40 %), die anderen Meldungen wechseln rechts.
- **Behoben**: Die Meldung wird grün und verschwindet nach der eingestellten Zeit (Standard 90 Sekunden).
- **Töne**, wenn eingeschaltet: einmal pro neuer Meldung, für die dringendste.
- Die Leiste lässt sich nicht wegklicken – sie verschwindet, wenn die Meldung beendet ist. Ausnahme ab 0.13.1: die
  eigene Meldung bei [nicht erreichbarem Server](darstellung.md#laptops-und-unterwegs) hat rechts „× Ausblenden“.

Mehrere Monitore, unterschiedliche DPI, Monitorwechsel, Auflösungsänderungen und Neustarts des Explorers
werden berücksichtigt.

## Vollbild und Remotedesktop

**Vollbildfenster** (Präsentationen, Videos, Remotedesktop im Vollbild): Mit *Über Vollbildfenstern sichtbar
bleiben* (Standard: an) legt sich die Leiste über den oberen bzw. unteren Streifen dieses Fensters. Das andere
Fenster wird nie verschoben oder verkleinert. Was die Leiste dabei verdeckt: oben Titelleisten maximierter
Fenster und die Verbindungsleiste einer Remotesitzung, unten deren Taskleiste. Ausgeschaltet verdecken
Vollbildfenster die Leiste.

**Wenn eine Remotedesktop-Sitzung einen Monitor ausfüllt** (klassischer Client `mstsc.exe`):

| Einstellung | Verhalten |
|---|---|
| *Leiste auf diesem Monitor ausblenden* (Standard) | Die lokale Leiste tritt auf diesem Monitor zur Seite. Der Client auf dem Terminalserver zeigt die Meldung in der Sitzung. **Voraussetzung:** Client auch auf den Terminalservern installiert – sonst sehen Anwender in der Vollbildsitzung nichts |
| *Leiste darüber anzeigen* | Die Leiste liegt über der Sitzung wie bei anderen Vollbildfenstern |
| *Experimentell: Sitzung aus dem Vollbild nehmen* | Solange eine Meldung angezeigt wird, verlässt eine Sitzung auf einem Monitor das Vollbild und wird neben die Leiste gesetzt; verschwindet die Leiste, kehrt sie ins Vollbild zurück. Sitzungen über mehrere Monitore bleiben unberührt |

Ein aktiver stiller Alarm ist immer sichtbar, auch über Vollbild und im Modus *Ausblenden*.

**Terminalserver**: Installiere die MSI auch auf den Session Hosts. Der Client läuft dann in jeder Sitzung,
reserviert dort Platz wie auf einem lokalen Desktop und zeigt die Meldungen des angemeldeten Benutzers.

## Verbindung und Ausfälle

- Der Client hält eine Long-Poll-Verbindung zum Server; neue Meldungen erscheinen in etwa einer Sekunde.
- Ist der Server nicht erreichbar, zeigt er den letzten bekannten Stand weiter und versucht es mit wachsenden
  Abständen erneut. Er meldet nie von sich aus „Behoben“.
- Mit [Server nicht erreichbar](darstellung.md#server-nicht-erreichbar) zeigt er nach einer einstellbaren Zeit eine
  eigene Meldung – ohne Ton, auch nach einem Neustart, während der Server weg ist (`offline.json`).
- Der Client spricht nur HTTPS (außer mit `localhost`). Das Zertifikat muss für Windows gültig sein.
- Ab 0.13 verabschiedet er sich beim Server, wenn der Benutzer sich abmeldet, Windows herunterfährt oder in den
  Ruhezustand geht (höchstens 2 Sekunden, ohne die Anmeldung aufzuhalten). Bis zum Aufwachen fragt er dann nicht
  mehr nach. Ab 0.14 nennt er dabei den Grund: abgemeldet, heruntergefahren oder Ruhezustand.

### Was jeder Computer gerade tut

**Computer → Übersicht** zeigt alle Computer der letzten 30 Tage in einer Liste, mit letztem Benutzer, Zustand und
Client-Version. Ein Klick auf eine Spalte sortiert, die Knöpfe darüber filtern und nennen die Anzahl:

| Zustand | Bedeutung |
|---|---|
| **Verbunden** | letzter Kontakt vor höchstens 90 Sekunden |
| **Meldet sich nicht** | [unerwartet still](#computer-die-sich-nicht-mehr-melden) |
| **Abgemeldet** | der Benutzer hat sich abgemeldet; Clients vor 0.14 nennen keinen Grund und stehen immer hier |
| **Ausgeschaltet** | ordentlich heruntergefahren (ab Client 0.14); auch während eines Neustarts, den Windows nicht unterscheidet |
| **Ruhezustand** | eingeschlafen, meldet sich nach dem Aufwachen wieder (ab Client 0.14) |
| **Zuletzt gesehen …** | alles andere, zum Beispiel länger ausgeschaltet |

**Veraltet** ist ein Client, der älter ist als der Installer auf dem Server. Ein Klick auf einen Computer zeigt seine
Angaben, die Gruppen und was er gerade zeigt; von dort schreibst du ihm mit **Meldung von Hand senden** eine Meldung.

**Grenze:** Meldet sich jemand ab und schaltet den Computer erst danach aus, bleibt **Abgemeldet** stehen, denn nach dem
Abmelden läuft kein Client mehr. Der nächste Kontakt setzt den Zustand in jedem Fall zurück.

**Gruppieren → Nach Gruppe** (ab 0.14 für alle Zustände) ordnet die Liste nach den AD-Gruppen, OUs, Entra-ID-Gruppen und
Benachrichtigungsgruppen, die irgendwo als Empfänger eingetragen sind. Es zählen die gerade angemeldeten Benutzer, sonst
der letzte. Der Server nutzt dafür nur, was er für die Empfänger ohnehin weiß; ein Computer kann in mehreren Gruppen
stehen.

### Terminalserver

Ab 0.14 erkennt der Client selbst, dass er auf einem Terminalserver läuft; bei der Installation ist nichts einzustellen.
Als Terminalserver gelten Windows-Server mit der Rolle *Remotedesktop-Sitzungshost* und Windows Enterprise mit mehreren
Sitzungen (Azure Virtual Desktop). Ein Server, auf dem sich nur Admins per Remotedesktop anmelden, zählt nicht dazu.

- In der Übersicht ist er **eine Zeile** mit Kennzeichen und der Zahl der verbundenen Benutzer; der Knopf
  **Terminalserver** zeigt nur diese. Die Suche findet ihn auch über jeden seiner Benutzer.
- Ein Klick zeigt **je Benutzer** die Gruppen und was er gerade sieht. Gruppen gelten je Benutzer, nicht für den Server.
- Er gilt erst als abgemeldet, wenn sich die letzte Sitzung verabschiedet hat; deren Grund zählt.
- Für die [Lizenz](lizenz.md#wie-gezählt-wird) ist er ein Computer.

### Computer, die sich nicht mehr melden

Unter **Computer → Übersicht → Meldet sich nicht** stehen die Computer, die unerwartet still sind; auf der Seite
**Meldungen** steht dann oben eine ruhige Zeile wie „12 Computer haben sich seit 10:31 nicht mehr gemeldet ·
Liste anzeigen“. Ohne Rot und ohne Ton, denn oft ist das einfach der Feierabend.

Ein Computer zählt, wenn er

- sich in den **letzten 24 Stunden** gemeldet hat – länger ausgeschaltete Computer (Wochenende, Urlaub) zählen nicht,
- seit **mehr als 5 Minuten** still ist (einstellbar über der Liste, 2–60 Minuten). Ein laufender Client meldet sich
  etwa alle 25 Sekunden; 5 Minuten sind also gut zehn verpasste Runden,
- und sich **nicht verabschiedet** hat (Abmelden, Herunterfahren, Ruhezustand, ab Client 0.13). Ältere Clients
  verabschieden sich nicht; ein ausgeschalteter Computer mit einem älteren Client steht deshalb bis zu 24 Stunden
  in der Liste. Auf einem Terminalserver beendet das Abmelden nur die eigene Sitzung: Er gilt erst als abgemeldet,
  wenn sich die letzte Sitzung verabschiedet hat.

Nach einem Neustart des Servers zählt die stille Zeit erst ab dem Start, damit ein Update keinen Fehlalarm auslöst.
Die Uhrzeit „seit 10:31“ steht nur da, wenn die Computer innerhalb einer Viertelstunde verstummt sind, sonst nur die
Anzahl.

Mit **Nach Gruppe** siehst du, ob nur eine Abteilung betroffen ist.

## Log

`%LOCALAPPDATA%\Notiflag\client.log` im Profil des Benutzers: Start, Konfigurationsfehler, Verbindungswechsel,
Entscheidungen zu Vollbild und Remotedesktop, Tastenkombination des stillen Alarms, Erscheinen und Verschwinden der
Meldung bei nicht erreichbarem Server mit der erkannten Ursache (ohne Titel und Text), Ergebnisse der Prüfziele und
das Verabschieden beim Abmelden oder Ruhezustand. Der Token steht nie im Log.

## Entfernen

```bat
msiexec /x Notiflag.msi /qn
```

Oder `uninstall.cmd` aus dem Paket, oder *Einstellungen → Apps* in Windows. Mit dem Skript installiert:
`scripts\uninstall-client.ps1`.

## Client bauen

Nur nötig, wenn du den Server selbst baust oder den Client unter eigenem Namen ausliefern willst.

- **GitHub Actions**: jeder Push baut `notiflag-client.exe` und `Notiflag.msi` (Artefakt
  `notiflag-client-windows-x64`).
- **Linux im Container**: `scripts/build-client.sh` → `dist/notiflag-client.exe`.
- **Windows**: `cd client && cargo build --release --locked`.

Die offiziellen Releases ab 0.10.1 sind signiert (EXE und MSI, „Gerhard Klein“, mit Zeitstempel); diese Dateien liefert
auch der Server aus. Selbst gebaute EXE und MSI sind nicht signiert. Signiere sie mit deinem Code-Signing-Zertifikat,
bevor du sie verteilst:

```bat
signtool sign /fd SHA256 /tr <RFC-3161-Zeitstempel-URL> /td SHA256 /sha1 <Fingerabdruck> notiflag-client.exe
```

Der Server signiert absichtlich nicht: Ein Signierschlüssel auf einem aus dem Netz erreichbaren Rechner wäre das
wertvollste Ziel der ganzen Installation.

Eigener Name (Ordner, Fensterklasse): Client mit `NOTIFLAG_APP_NAME=Acme` bauen, MSI mit
`-d Name=Acme -d Manufacturer="Acme GmbH"`, Skript mit `-Name Acme`. Alles, was auf der Leiste steht, kommt ohnehin
vom Server.
