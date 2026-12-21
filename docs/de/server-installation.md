---
id: server
title: Server installieren und betreiben
description: Notiflag-Server mit Docker installieren, per HTTPS erreichbar machen, Updates einspielen und Daten sichern – alles für den laufenden Betrieb.
lang: de
slug: server-installation
order: 3
---

# Server installieren und betreiben

Der Notiflag-Server ist ein einzelner Container mit einer SQLite-Datenbank. Er braucht einen HTTPS-Reverse-Proxy
davor und sonst nichts.

## Voraussetzungen

| | |
|---|---|
| Betriebssystem | Linux mit Docker Engine und Docker Compose (Plugin `docker compose`) |
| Größe | Eine kleine VM reicht; die Datenbank wächst mit der Zahl der Meldungen, nicht der PCs |
| Netz eingehend | HTTPS (443) vom Reverse-Proxy: von allen Windows-PCs und von den Monitoring-Systemen, die Meldungen schicken |
| Netz ausgehend | nur wenn genutzt: Lizenzportal `licensestatusbar.it-klein.com` (mit `LICENSE_KEY`), der Hub deines Dienstleisters (`HUB_URL`), Microsoft (`login.microsoftonline.com`, `graph.microsoft.com` für Entra ID und Microsoft 365), dein Domain Controller (Active Directory) |
| Zertifikat | Ein Zertifikat, dem die Windows-PCs vertrauen (öffentlich oder aus deiner internen CA) |

## Installation

Ohne Git und ohne Build: `compose.yaml` und `setup.sh` aus dem
[neuesten Release](https://github.com/GerryCrooked/notiflag/releases/latest) reichen. Das Image enthält den Server und den
Windows-Installer `Notiflag.msi`.

```bash
mkdir notiflag && cd notiflag
base=https://github.com/GerryCrooked/notiflag/releases/latest/download
curl -fsSL -O "$base/compose.yaml" -O "$base/setup.sh" -O "$base/SHA256SUMS.txt"
sha256sum --ignore-missing -c SHA256SUMS.txt   # compose.yaml: OK, setup.sh: OK
sh setup.sh                                    # legt .env mit zufälligen Tokens an, nur für dich lesbar
docker compose up -d
```

`setup.sh` überschreibt nie eine vorhandene `.env`. Behalte den Ordnernamen: Das Daten-Volume heißt
`<Ordner>_status-data`, hier `notiflag_status-data`. In einem anderen Ordner würde Compose mit einem leeren starten.

### Image und Version

| In `.env` | Standard | Bedeutung |
|---|---|---|
| `NOTIFLAG_IMAGE` | `docker.io/notiflag/server` | Alternative: `ghcr.io/gerrycrooked/notiflag` (GitHub Container Registry, dasselbe Image) |
| `NOTIFLAG_VERSION` | die Release-Linie der `compose.yaml`, z. B. `0.13` | `0.13` = neueste 0.13.x, aktualisiert per `docker compose pull`; `0.13.0` = genau diese Version |

Tags: `0.13.0` = genau dieses Release, `0.13` = neueste Version der Release-Linie, `latest` = neuestes Release, `edge` =
aktueller Entwicklungsstand (nur GitHub Container Registry, nicht für den Betrieb). Jedes Release-Image hat eine SBOM
und einen Herkunftsnachweis (Provenance) und wird vor der Veröffentlichung auf bekannte Schwachstellen geprüft.

Die Weboberfläche zeigt unten links die genaue Version: Vorabversionen als `0.13.0-rc.1`, das `edge`-Image als
`0.13.0-edge`, einen aus dem Quellcode gebauten Server (`compose.dev.yaml`) als `0.13.0-dev`.

### Aus dem Quellcode bauen

```bash
git clone https://github.com/GerryCrooked/notiflag.git notiflag && cd notiflag
scripts/setup.sh
docker compose -f compose.yaml -f compose.dev.yaml up -d --build
```

Ein selbst gebauter Server enthält keinen Windows-Installer. Lege `Notiflag.msi` unter `/data/Notiflag.msi` im
Volume ab (oder setze `CLIENT_MSI`), damit die Seite **Computer** das Paket anbietet – siehe
[Windows-Client](windows-client.md#client-bauen).

### Vor 0.8.1 aus einem Git-Checkout installiert

Bis 0.8.0 begann die Installation mit `git clone`. Solche Installationen laufen weiter:

- **Mit einer `compose.override.yaml`, die `image:` setzt** (der bisher empfohlene Weg): Es ändert sich nichts, deine
  Override-Datei bestimmt weiter das Image. Den Checkout kannst du löschen. Behalte `.env`, `compose.override.yaml` und
  den Ordner und lege die `compose.yaml` aus dem Release daneben.
- **Aus dem Quellcode gebaut** (`docker compose up -d --build`): Nach `git pull` lädt `compose.yaml` stattdessen das
  veröffentlichte Image. Wer weiter selbst bauen will, nimmt `compose.dev.yaml` wie oben.

### Erster Start

```bash
docker compose ps          # Status "healthy"
curl http://127.0.0.1:8080/health
# ok
```

Anmelden unter `http://127.0.0.1:8080` mit dem `ADMIN_TOKEN` aus `.env` (oder mit einem Konto aus Active
Directory, siehe [Active Directory](active-directory.md)). Alle Einstellungen in `.env` erklärt
[Konfiguration](konfiguration.md).

Von einem anderen PC aus klappt die Anmeldung nur über **HTTPS**: Das Sitzungs-Cookie ist `Secure`, über
`http://<server>:8080` verwirft es der Browser, und du landest sofort wieder auf der Anmeldeseite. Richte zuerst den
Reverse-Proxy ein oder nimm einen SSH-Tunnel auf `127.0.0.1`.

Der Container läuft mit schreibgeschütztem Dateisystem, ohne Capabilities und mit `no-new-privileges`; nur
`/data` ist beschreibbar.

## HTTPS-Reverse-Proxy

Der Server spricht HTTP und lauscht standardmäßig nur auf `127.0.0.1:8080`. Davor gehört ein Reverse-Proxy mit
TLS. Wichtig:

- **Lange Anfragen erlauben.** Die Clients halten eine Verbindung bis zu 55 Sekunden offen (Long-Poll). Ein
  Lese-Timeout von mindestens 60 Sekunden ist nötig; die meisten Proxys haben das als Standard.
- **`X-Forwarded-For` setzen.** Der Server protokolliert damit die Absender-Adresse eines stillen Alarms.
- **Nicht puffern.** Antworten sind klein; Puffern verzögert nur.

**Caddy** (holt das Zertifikat selbst):

```caddy
status.example.com {
    reverse_proxy 127.0.0.1:8080
}
```

**nginx**:

```nginx
server {
    listen 443 ssl;
    server_name status.example.com;
    ssl_certificate     /etc/ssl/status.example.com.crt;
    ssl_certificate_key /etc/ssl/status.example.com.key;

    location / {
        proxy_pass http://127.0.0.1:8080;
        proxy_set_header Host $host;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_read_timeout 75s;
        proxy_buffering off;
    }
}
```

Läuft der Proxy in einem anderen Container, setze `BIND_ADDRESS` in `.env` auf eine Adresse, die er erreicht,
oder hänge beide Container in dasselbe Docker-Netz.

**Wer muss den Server erreichen?**

| Von | Pfad |
|---|---|
| Windows-Clients | `/api/client/…`, `/api/sounds/…` |
| Monitoring, Ticketsysteme, Skripte | `/api/hooks/…` |
| Admins im Browser | alles andere |

Cloud-Dienste (Azure Monitor, Jira Cloud, NinjaOne, Datto RMM …) senden aus dem Internet. Wenn du die
Weboberfläche intern halten willst, gib nach außen nur `/api/hooks/` frei.

## Aktualisieren

```bash
docker compose pull && docker compose up -d
```

Mit dem Standard für `NOTIFLAG_VERSION` kommt so die neueste Version der Release-Linie (zum Beispiel jede 0.10.x). Für
eine neue Release-Linie lies zuerst die [Versionshinweise](https://github.com/GerryCrooked/notiflag/releases) und
setze dann `NOTIFLAG_VERSION` in `.env` oder nimm die `compose.yaml` aus dem neuen Release. Steht eine genaue Version
in `.env`, ändere die Nummer. **Aus dem Quellcode:**
`git pull --ff-only && docker compose -f compose.yaml -f compose.dev.yaml up -d --build`.

Die Datenbank wird beim Start automatisch auf den neuen Stand gebracht. Server und Clients sind unabhängig
voneinander aktualisierbar; aktualisiere zuerst den Server, dann die Clients (neue MSI über die Softwareverteilung).
Die Seite **Computer** markiert Clients, die älter sind als der Installer des Servers.

**Update-Hinweis:** Gibt es ein neueres Release, zeigt die Weboberfläche angemeldeten Admins über der Versionsnummer
„Version … verfügbar“, mit Link zu diesem Abschnitt und zu den Versionshinweisen. Installiert wird nichts automatisch.
Der Server fragt dafür alle 6 Stunden bei GitHub das neueste Release ab; GitHub sieht die Adresse des Servers, sonst
wird nichts übertragen. Ohne Internetzugang oder wenn Vorgaben es verlangen: `UPDATE_CHECK=no` in `.env`.

**Vor dem Update auf 0.13.0:** Der Server legt ab jetzt jeden Tag eine Sicherung im Datenvolume ab und behält die letzten
7. Plane dafür Speicherplatz ein, jede ist höchstens etwa so groß wie die Datenbank (*Einstellungen → Sicherung*, `0`
schaltet das ab). Beim Rückschritt auf 0.12 laufen Server und Clients weiter, aber ohne die Offline-Meldung und ohne
neue Sicherungen. Speicherst du dort Einstellungen, gehen die zur Offline-Meldung verloren.

**Vor dem Update auf 0.12.0:** Regeln können ab 0.12 in Ordnern liegen, und Monitoring-Regeln lassen sich ausschalten.
Beim Rückschritt auf 0.11 greifen ausgeschaltete Monitoring-Regeln wieder. Die erste Änderung an den Regeln des stillen
Alarms entfernt dort alle Ordner. Exportiere die Regeln oder sichere die Datenbank vor dem Update.

**Vor dem Update auf 0.11.0:** Die Regeln des stillen Alarms ziehen beim ersten Start aus den Einstellungen in eine
eigene Tabelle um. Beim Rückschritt auf 0.10 fehlen sie dort: Es gelten die Standard-Einstellungen, bis du wieder
aktualisierst oder die vorher exportierten Regeln importierst (*Einstellungen → Stiller Alarm → Exportieren*). Exportiere
sie oder sichere die Datenbank vor dem Update.

**Vor dem Update auf 0.10.0** (nur mit Verbindung zu einem [Hub](dienstleister-hub.md)): Dein Dienstleister sieht künftig nur noch
Benachrichtigungsgruppen, die du freigibst. Die vorhandenen bleiben beim Update freigegeben; prüfe sie danach unter
*Einstellungen → Gruppen*. Neue sind nicht freigegeben. Im Hub selbst braucht jede neue Meldung, Regel und Integration
einen gewählten Empfänger.

Beim Rückschritt von 0.10 auf 0.9 gehen die [Regeln des stillen Alarms](stiller-alarm.md#regeln-andere-empfänger-je-nach-auslöser)
verloren, sobald dort Einstellungen gespeichert werden; es gelten die Standard-Einstellungen. Sichere vorher die Datenbank.

**Vor dem Update auf 0.9.0:**

- **Verschachtelte AD-Gruppen zählen jetzt mit.** Eine Meldung an eine AD-Gruppe erreicht auch Benutzer, die nur über eine
  Untergruppe dazugehören. Prüfe Empfänger, Regeln und Benachrichtigungsgruppen mit AD-Gruppen. Die Anmeldung an der
  Weboberfläche bleibt direkten Mitgliedern von `AD_ADMIN_GROUP` vorbehalten.
- **Konfigurationsfehler** beenden den Start mit einer klaren Zeile im Log. `HUB_URL` und `HUB_TOKEN` nur zusammen setzen.
- Für Entra-Empfänger Server **und** Clients auf 0.9.0 bringen, siehe [Entra ID](entra-id.md).

**Vor dem Update auf 0.8.0:** Prüfe, ob im Daten-Volume eine `statusbar.sqlite`, aber keine `notiflag.sqlite` liegt (eine
Installation aus der Zeit, als Notiflag noch Statusbar hieß). Der Server findet diese Datei nicht mehr von selbst und würde
leer starten. Setze dann vorher `DATABASE_PATH=/data/statusbar.sqlite` in der `.env`. Steht in deiner eigenen
`compose.override.yaml` noch ein Dienst `statusbar`, benenne ihn in `notiflag` um. Clients vor 0.6 erst auf 0.7.1
aktualisieren, dann auf 0.8.0.

## Sichern und Wiederherstellen

Alle Daten – Meldungen, Einstellungen, Logo, eigene Töne, Gruppen, Regeln, Integrationen, Computer – liegen in der
Datenbank `/data/notiflag.sqlite` im Volume `status-data`, dazu eventuell eigene Sprachdateien unter `/data/locales`.
Nicht in der Datenbank steht die `.env` mit Tokens, Passwörtern und Lizenzschlüssel: Sichere sie getrennt. Ohne die
Tokens müssen alle Clients neu verteilt werden.

### In der Weboberfläche

Unter **Einstellungen → Sicherung** (ab 0.13):

- **Sicherung herunterladen** liefert eine Datei `notiflag-backup-<Datum>.nfbackup` mit dem Stand dieses Moments, im
  laufenden Betrieb. Sie ist immer mit einem Passwort verschlüsselt (mindestens 10 Zeichen; AES-256-GCM, Schlüssel
  über PBKDF2-HMAC-SHA256 mit 600.000 Runden). Das Passwort lässt sich nicht wiederherstellen – ohne es ist die
  Sicherung wertlos.
- **Sicherungen auf dem Server:** Einmal am Tag legt der Server eine Sicherung in `/data/backups` ab (anderer Ordner
  mit `BACKUP_DIR`). Aufbewahrt werden die letzten 7, einstellbar; `0` schaltet das ab. Die Dateien sind ZIP-Archive
  mit `manifest.json` und `notiflag.sqlite` und **nicht verschlüsselt** – wie die Datenbank daneben. Weil sie im
  selben Volume liegen, schützen sie vor Fehlbedienung, nicht vor dem Verlust des Servers: Lade regelmäßig eine
  Sicherung herunter oder sichere das Volume zusätzlich woanders.
- **Sicherung wiederherstellen:** Datei und Passwort wählen, dann **Sicherung prüfen**. Der Server prüft Prüfsumme,
  Datenbank und Version und zeigt, was die Sicherung enthält und was jetzt da ist. Erst **Alle Daten durch diese
  Sicherung ersetzen** ändert etwas: Der aktuelle Stand wird vorher als *Vor einer Wiederherstellung* auf dem Server
  gesichert (die letzten 5 bleiben), dann ersetzt die Sicherung alle Daten – ohne Neustart. Desktops, Hub-Verbindung
  und Entra ID holen sich den neuen Stand von selbst. Sicherungen aus der Liste auf dem Server lassen sich genauso
  wiederherstellen; ein Fehlgriff ist also mit der Sicherung *Vor einer Wiederherstellung* rückgängig zu machen.

Gut zu wissen:

- Eine Sicherung einer älteren Version lässt sich wiederherstellen und wird dabei auf den aktuellen Stand gebracht.
  Eine Sicherung einer neueren Version nicht: Aktualisiere zuerst den Server.
- Sicherungen eines Notiflag-Servers und eines [Hubs](dienstleister-hub.md) lassen sich nicht gegenseitig einspielen.
- Mit der Datenbank kommt die Installations-ID der Lizenz zurück. Für einen Umzug ist das richtig; zwei Server aus
  derselben Sicherung zählen aber als eine Installation.
- Hochgeladene Sicherungen dürfen höchstens 512 MB groß sein (`BACKUP_MAX_MB`). Während einer Sicherung braucht der
  Server kurz etwa das Zwei- bis Dreifache der Datenbankgröße an Arbeitsspeicher; der Server bleibt dabei erreichbar.
- Sichern und wiederherstellen darf, wer sich an der Weboberfläche anmelden darf. Jeder Vorgang steht mit dem
  Namen im Server-Log, das Passwort nie.
- Per API: siehe [API → Sicherung](api.md#sicherung).

### Das ganze Volume

Auch ohne Weboberfläche, zum Beispiel für eine Sicherung des Hosts:

```bash
docker compose stop
docker run --rm -v notiflag_status-data:/data -v "$PWD":/backup alpine \
  tar czf /backup/notiflag-data-$(date +%F).tgz -C /data .
docker compose start
```

Der Volume-Name ist `<Ordnername>_status-data` (hier `notiflag`); `docker volume ls` zeigt ihn. Wiederherstellen:
Container stoppen, Archiv ins (leere) Volume entpacken, starten. Sichere zusätzlich `.env` – ohne die Tokens
müssen alle Clients neu verteilt werden.

Im laufenden Betrieb geht es auch ohne Stopp, wenn `sqlite3` auf dem Host installiert ist:
`sqlite3 <Volume-Pfad>/notiflag.sqlite ".backup '/backup/notiflag.sqlite'"`.

## Server umziehen

1. Auf dem alten Server sichern (siehe oben), `.env` mitnehmen.
2. Auf dem neuen Server installieren, Volume wiederherstellen, mit derselben `.env` starten. Oder: mit derselben
   `.env` leer starten und unter **Einstellungen → Sicherung** die heruntergeladene Sicherung einspielen.
3. DNS-Name des Servers auf die neue Adresse zeigen lassen. Clients und Monitoring merken nichts.

Ändert sich die Adresse, verteile die MSI neu mit `SERVERURL=<neu>`: Ein laufender Client übernimmt den neuen
Wert innerhalb einer halben Minute.

## Logs und Zustand

```bash
docker compose logs -f notiflag                         # alles
docker compose logs notiflag | grep "monitoring event"  # eingehende Monitoring-Ereignisse
```

`GET /health` antwortet `ok`, `GET /api/meta` liefert Version und Namen. Den Zustand von Lizenz, Hub-Verbindung
und Microsoft 365 zeigt die Weboberfläche unter **Einstellungen** (Unterseiten *Allgemein* und *Monitoring*).
