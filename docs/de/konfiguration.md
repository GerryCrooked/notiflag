---
id: configuration
title: Konfiguration
seo_title: Notiflag-Server konfigurieren: alle Einstellungen – Doku
description: Alle Einstellungen des Notiflag-Servers im Überblick: Variablen in der .env-Datei, Optionen in der Weboberfläche, Standardwerte und Beispiele.
lang: de
slug: konfiguration
order: 4
---

# Konfiguration

Notiflag hat zwei Orte für Einstellungen:

- **`.env`** neben `compose.yaml`: Geheimnisse, Netz, Verzeichnisdienst, Entra ID, Lizenz, Hub, Microsoft 365. Änderungen
  gelten nach `docker compose up -d`.
- **Weboberfläche → Einstellungen**: alles, was die Anwender sehen und hören. Änderungen gelten sofort auf allen
  Clients. Integrationen, Regeln und Gruppen haben eigene Seiten: **Monitoring**, **Regeln** und **Computer → Gruppen**.

## Einstellungen in `.env`

### Grundlagen

| Variable | Standard | Bedeutung |
|---|---|---|
| `ADMIN_TOKEN` | – (Pflicht) | Anmeldung an der Weboberfläche und Admin-API. Zufällig, mindestens 32 Zeichen: `openssl rand -hex 32` |
| `CLIENT_TOKEN` | – (Pflicht) | Damit lesen die Clients ihre Meldungen. Zufällig, mindestens 32 Zeichen, anders als `ADMIN_TOKEN` |
| `HTTP_PORT` | `8080` | Port, unter dem der Container auf dem Host erreichbar ist |
| `BIND_ADDRESS` | `127.0.0.1` | Adresse auf dem Host. `127.0.0.1` = nur für einen Reverse-Proxy auf demselben Host |
| `RETENTION_DAYS` | `90` | Wie lange beendete Meldungen in der Historie bleiben |
| `RUST_LOG` | `info` | Ausführlichkeit des Logs (`warn`, `info`, `debug`) |
| `DATABASE_PATH` | `/data/notiflag.sqlite` | Datenbankdatei im Container |
| `LOCALES_DIR` | `/data/locales` | Ordner für hochgeladene oder eigene Sprachdateien (siehe [Darstellung und Töne](darstellung.md#sprache)) |
| `BACKUP_DIR` | `backups` neben der Datenbank, also `/data/backups` | Ordner der Sicherungen auf dem Server (siehe [Sichern und Wiederherstellen](server-installation.md#sichern-und-wiederherstellen)) |
| `BACKUP_MAX_MB` | `512` | Größte Sicherung, die sich hochladen und wiederherstellen lässt (1 bis 4000) |
| `CLIENT_MSI` | `/data/Notiflag.msi`, sonst der im Image | Installer, den **Computer → Installieren** anbietet |
| `ADMIN_SESSION_HOURS` | `8` | Wie lange eine Anmeldung an der Weboberfläche gilt |
| `UPDATE_CHECK` | `yes` | `no` = nicht bei GitHub nach neuen Releases fragen; die Weboberfläche zeigt dann keinen Update-Hinweis. Siehe [Aktualisieren](server-installation.md#aktualisieren) |
| `UPDATE_CHECK_HOURS` | `6` | Abstand dieser Abfrage (1 bis 168) |
| `NOTIFLAG_VERSION`, `NOTIFLAG_IMAGE` | `0.13`, `docker.io/notiflag/server` | Liest Docker Compose, nicht der Server: Version und Image. Siehe [Image und Version](server-installation.md#image-und-version) |

Ein Wechsel von `CLIENT_TOKEN` trennt alle Clients, bis sie den neuen Token haben (MSI mit `CLIENTTOKEN=<neu>`
neu verteilen).

### Active Directory

| Variable | Standard | Bedeutung |
|---|---|---|
| `AD_ENABLED` | `no` | `yes` = Anmeldung mit Verzeichniskonto, Empfänger nach Gruppe, OU und Benutzer |
| `AD_URL` | – | `ldap://dc01.example.local:389` (mit StartTLS) oder `ldaps://dc01.example.local:636` |
| `AD_BIND_DN` | – | Lese-Konto, z. B. `CN=svc_notiflag,OU=Service Accounts,DC=example,DC=local` |
| `AD_BIND_PASSWORD` | – | Passwort des Lese-Kontos |
| `AD_BASE_DN` | – | Suchbasis, z. B. `DC=example,DC=local` |
| `AD_ADMIN_GROUP` | `Notiflag-Admins` | Mitglieder dieser Gruppe dürfen sich an der Weboberfläche anmelden. Setze sie ausdrücklich |
| `AD_USER_FILTER` | aktive Benutzerkonten | LDAP-Filter für die Benutzer, die Notiflag kennt |
| `AD_SYNC_SECONDS` | `300` | Abstand des Abgleichs mit dem Verzeichnis |

Details und Zertifikate: [Active Directory](active-directory.md).

### Entra ID

| Variable | Standard | Bedeutung |
|---|---|---|
| `ENTRA_ENABLED` | `no` | `yes` = Empfänger nach Entra-Gruppe und Entra-Benutzer |
| `ENTRA_TENANT_ID` | – | Mandanten-ID (eine GUID, kein Domänenname) |
| `ENTRA_CLIENT_ID` | – | Anwendungs-ID der App-Registrierung im eigenen Tenant |
| `ENTRA_CERT_PATH` | `/run/secrets/entra.pem` | Privater Schlüssel und Zertifikat im Container; legt `setup-entra.sh` an |
| `ENTRA_SYNC_MINUTES` | `15` | Abstand, in dem die Mitglieder der verwendeten Gruppen neu gelesen werden (5 bis 1440) |

Einrichtung Schritt für Schritt: [Entra ID](entra-id.md).

### Lizenz, Hub, Microsoft 365

| Variable | Bedeutung |
|---|---|
| `LICENSE_KEY` | Lizenzschlüssel (`SBL-…`), nötig ab 11 PCs ohne Hub. Siehe [Lizenz](lizenz.md) |
| `LICENSE_URL` | Anderes Lizenzportal (nur für Tests) |
| `HUB_URL`, `HUB_TOKEN` | Verbindung zum Hub deines IT-Dienstleisters. Immer beide setzen oder keine, sonst startet der Server nicht. Siehe [Für IT-Dienstleister](dienstleister-hub.md) |
| `M365_TENANT_ID`, `M365_CLIENT_ID`, dazu `M365_CERT_PATH` (Zertifikat) oder `M365_CLIENT_SECRET` bzw. `M365_CLIENT_SECRET_FILE` | Microsoft 365 Service Health (in Entwicklung). Mit `ENTRA_ENABLED=yes` genügt `M365_TENANT_ID`: App und Zertifikat werden mitgenutzt. Weitere `M365_*`: [Anleitung](https://github.com/GerryCrooked/notiflag/blob/main/integrations/microsoft-365/README.md) |
