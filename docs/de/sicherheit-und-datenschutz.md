---
id: security
title: Sicherheit und Datenschutz
description: Sicherheitsmodell, gespeicherte Daten, Datenflüsse und bewusste Grenzen von Notiflag – bitte vor dem Rollout im Unternehmen in Ruhe lesen.
lang: de
slug: sicherheit-und-datenschutz
order: 14
---

# Sicherheit und Datenschutz

Vor dem Rollout lesen. Notiflag ist bewusst klein gehalten: ein Server, den du selbst betreibst, ohne Cloud und ohne
Telemetrie.

## Sicherheitsmodell

| Thema | Umsetzung |
|---|---|
| **Transport** | Der Server spricht HTTP hinter einem TLS-Reverse-Proxy und lauscht standardmäßig nur auf `127.0.0.1`. Der Client verweigert Server ohne HTTPS (außer `localhost`). |
| **Anmeldung an der Weboberfläche** | Mit `ADMIN_TOKEN` oder einem Verzeichniskonto aus `AD_ADMIN_GROUP`. Sitzungs-Cookie `Secure`, `HttpOnly`, `SameSite=Strict`, gültig `ADMIN_SESSION_HOURS`. Wegen `Secure` bleibt man nur über HTTPS angemeldet (Ausnahme in den meisten Browsern: `http://127.0.0.1` und `http://localhost`). Fehlgeschlagene Anmeldungen werden verzögert; es gibt keine Kontosperre. |
| **Tokens** | `ADMIN_TOKEN` (alles) und `CLIENT_TOKEN` (Meldungen lesen, stillen Alarm auslösen) liegen in `.env`: zufällig, mindestens 32 Zeichen, verschieden. Tokens der Quellen werden einmal angezeigt, nur als SHA-256-Hash gespeichert, nie exportiert und lassen sich ersetzen (ab 0.14); der Token einer Quelle kann nur seine eigenen Meldungen öffnen und beenden. |
| **Gemeinsamer Client-Token** | Alle Arbeitsplätze nutzen denselben `CLIENT_TOKEN`, lesbar für lokale Benutzer. Der Client meldet Benutzer- und Computernamen selbst. Empfänger steuern daher, **wem eine Meldung angezeigt wird**, nicht wer sie lesen **könnte**. Keine vertraulichen Inhalte in Meldungen. |
| **Verzeichnis** | LDAP mit StartTLS oder LDAPS und Zertifikatsprüfung, nur lesendes Konto. Verschachtelte Gruppen zählen für Empfänger, nicht für die Admin-Anmeldung. |
| **Entra ID** | Eigene App-Registrierung in deinem Tenant, nur lesende Rechte, Anmeldung mit Zertifikat statt Kennwort; der private Schlüssel bleibt auf dem Server. Welches Konto an einem PC sitzt, übernimmt der Server nicht vom Client, sondern prüft ein von Microsoft signiertes Token. Siehe [Entra ID](entra-id.md). |
| **Container** | Schreibgeschütztes Dateisystem, keine Capabilities, `no-new-privileges`; beschreibbar ist nur `/data`. |
| **Desktop-Client** | Läuft pro Benutzersitzung ohne Adminrechte. Er erzeugt und positioniert nur eigene Fenster (einzige Ausnahme: die ausdrücklich experimentelle Remotedesktop-Option). Signiere EXE und MSI vor der Verteilung. |
| **Töne** | Nur Admins laden WAV-Dateien hoch (bis 1 MB, Prüfung auf RIFF/WAVE). Andere als die angebotenen Windows-Tonnamen werden verworfen. |
| **Offline** | Ist der Server nicht erreichbar, zeigen Clients den letzten Stand weiter und melden nie von sich aus „Behoben“. |

**Empfehlungen:** Weboberfläche per Netz oder Reverse-Proxy auf das Admin-Netz beschränken; nach außen höchstens
`/api/hooks/` freigeben; `.env` mit Rechten `600` (macht `scripts/setup.sh`); Tokens bei Verdacht wechseln.

## Kein Alarmierungssystem

Die Zustellung ist „best effort“, es gibt keine Empfangsbestätigung. Nutze Notiflag nicht als einzigen Kanal für
sicherheitskritische Alarme – das gilt besonders für den [stillen Alarm](stiller-alarm.md).

## Welche Daten gespeichert werden

Alles liegt in einer SQLite-Datei auf deinem Server:

| Daten | Inhalt | Aufbewahrung |
|---|---|---|
| Meldungen | Titel, Text, Dringlichkeit, Empfänger, Zeiten, wer angelegt/freigegeben/geändert/beendet hat (Benutzername, `api`, Quelle, Dienstleister, `alarm:<benutzer>@<computer>`) | beendet: `RETENTION_DAYS` (Standard 90) Tage |
| Computer | Computername, zuletzt angemeldeter Benutzer, Client-Version, letzter Kontakt, Zeitpunkt der letzten Abmeldung (ab 0.13, für die Übersicht „Computer, die sich nicht mehr melden“); ab 0.14 auch deren Grund (abgemeldet, heruntergefahren, Ruhezustand; nur bis zum nächsten Kontakt), Zeitpunkt des ersten Kontakts und ob es ein Terminalserver ist | angezeigt und gezählt 30 Tage; ein Eintrag je Computer bleibt gespeichert (derzeit ohne automatische Löschung) |
| Sitzungen | Computername, Benutzer, letzter Kontakt, mit Entra ID auch die Objekt-ID des geprüften Kontos; nötig für den stillen Alarm auf Terminalservern | etwa 10 Minuten nach dem letzten Kontakt |
| Wo eine Meldung angekommen ist (ab 0.14) | je Meldung ein Prüfwert (Hash) aus Meldungs-ID, Computer und Benutzer, nur zum Zählen. Er sieht in jeder Meldung anders aus, Listen „wer hat was gesehen“ gibt es nicht. Wer die Datenbank und die Namen hat, könnte ihn nachrechnen. Stille Alarme sind ausgenommen | nur solange die Meldung läuft, danach bleibt nur die Zahl |
| Einstellungen | Branding, Leiste, Töne, stiller Alarm, Benachrichtigungsgruppen, Favoriten, Textvorlagen, Quellen (Token als Hash), Regeln, Namen gelöschter Quellen, solange Regeln sie nennen | bis zur Änderung |
| Sicherungen auf dem Server | alles aus dieser Tabelle, was in der Datenbank steht, als Kopie in `/data/backups` | automatische: die letzten 7 (einstellbar, `0` = keine); vor einer Wiederherstellung: die letzten 5; von Hand angelegte: bis zum Löschen |
| Verzeichnis | Benutzernamen, Gruppen, OUs aus dem AD | nur im Arbeitsspeicher, regelmäßig neu gelesen |
| Entra-Empfänger (nur mit `ENTRA_ENABLED=yes`) | Name und Objekt-ID der als Empfänger verwendeten Gruppen und Benutzer (bei Benutzern auch der Anmeldename), dazu die Objekt-IDs der Gruppenmitglieder ohne Namen | solange verwendet, danach 24 Stunden |
| Entra-Konto am Computer (nur mit `ENTRA_ENABLED=yes`) | Objekt-ID des zuletzt geprüften Kontos je Computer; das Token selbst wird nie gespeichert | wie *Computer* |

**Auf den Computern** legt der Client im Profil des Benutzers (`%LOCALAPPDATA%\Notiflag`) nur ab: eigene Töne, das
Log und – wenn [Server nicht erreichbar](darstellung.md#server-nicht-erreichbar) an ist – `offline.json` mit den
Einstellungen dieser Meldung samt Prüfzielen (Hostnamen, Adressen), dem Aussehen der Leiste und einem Ja oder Nein,
ob dieser Benutzer an diesem Computer Admin-Empfänger ist. Mit *Unterwegs nichts anzeigen* (ab 0.13.1, Standard an)
stehen dort auch bis zu 20 Netze, über die der Computer den Server erreicht hat (Gateway-Adressen, DNS-Suffix oder
VPN-Adapter), und ob zuletzt ein Kabel steckte. Diese Angaben verlassen den Computer nie. Keine Meldungen, keine Benutzer- oder Gruppenlisten,
keine Kennungen anderer Personen. Ist die Einstellung aus, löscht der Client die Datei.

**Personenbezogen** sind vor allem Benutzernamen (letzter Benutzer pro Computer, Admins in der Historie, Auslöser
stiller Alarme) und Computernamen, die auf Personen schließen lassen. Grundlage ist typischerweise das berechtigte
Interesse am IT-Betrieb; für den stillen Alarm empfiehlt sich eine Information der Anwender und – wo vorhanden – die
Einbindung von Betriebsrat und Datenschutzbeauftragten.

**Für Verzeichnis von Verarbeitungstätigkeiten und AVV:** Mit Entra ID kommen Objekt-IDs von Gruppenmitgliedern und des
angemeldeten Kontos dazu. Betreibt ein Dienstleister den Server für dich, gehören sie in die Liste der Datenarten eures
Vertrags zur Auftragsverarbeitung. Der Abruf läuft zwischen deinem Server und deinem eigenen Microsoft-Tenant; der
Hersteller von Notiflag erhält davon nichts.

Mit einem [Hub](dienstleister-hub.md#was-an-den-hub-geht) gehören die Daten, die an den Dienstleister gehen, ebenfalls in
diese Liste. Entra-Benutzer, Entra-Gruppen und Mitglieder von Gruppen gehen nicht an den Hub, Namen von
Benachrichtigungsgruppen nur, wenn du sie freigibst.

## Welche Daten den Server verlassen

| Ziel | Nur wenn | Was |
|---|---|---|
| Lizenzportal | `LICENSE_KEY` gesetzt | Schlüssel, zufällige Installations-ID, Version, Name, Anzahl Computer – siehe [Lizenz](lizenz.md#was-an-das-lizenzportal-geht) |
| Hub des Dienstleisters | `HUB_URL` gesetzt | Version und Name des Servers; Computernamen mit Client-Version und letztem Kontakt; Titel und Dringlichkeit aller aktiven Meldungen; Namen der freigegebenen Benachrichtigungsgruppen; Zustand der Hub-Meldungen mit dem Namen des Admins, der gehandelt hat; bei stillen Alarmen meist Benutzer- und Computername sowie wer sich kümmert; mit Entra ID, wann der letzte Abgleich war und ob er veraltet ist – siehe [Für IT-Dienstleister](dienstleister-hub.md#was-an-den-hub-geht) |
| Microsoft Graph | `M365_*` gesetzt | Abruf der Service-Health-Störungen deines Tenants; es werden keine Daten an Microsoft gesendet außer der Anmeldung |
| Microsoft Entra ID und Graph | `ENTRA_ENABLED=yes` | Anmeldung mit Zertifikat; Suche nach Gruppen und Benutzern mit dem eingegebenen Text, Abruf der Mitglieder verwendeter Gruppen. Meldungen werden nicht übertragen |
| Domain Controller | `AD_ENABLED=yes` | Lesende LDAP-Abfragen |
| GitHub (`api.github.com`) | `UPDATE_CHECK` nicht `no` (standardmäßig an) | Alle 6 Stunden eine Abfrage des neuesten Releases, für den Update-Hinweis. Über deine Installation wird nichts übertragen; GitHub sieht die Adresse des Servers |

Sonst nichts: keine Telemetrie, keine Nutzungsstatistik, keine externen Schriften oder Skripte in der Weboberfläche.

## Protokolle

- **Server-Log** (`docker compose logs`): Starts, Monitoring-Ereignisse (Quelle, Schlüssel, Ergebnis),
  Verzeichnisabgleich, stille Alarme mit Benutzer, Computer, Gerät vor der Remotedesktop-Sitzung (ab 0.14) und Absenderadresse. Rotation über die Log-Einstellungen
  von Docker.
- **Client-Log** `%LOCALAPPDATA%\Notiflag\client.log`: Start, Verbindung, Entscheidungen zur Anzeige, Namen der
  Prüfziele mit erreichbar/nicht erreichbar, erkannte Ursache bei nicht erreichbarem Server. Nie der Token, nie Titel
  oder Text einer Meldung.

Es gibt noch kein eigenes Audit-Log für Änderungen an Einstellungen.

## Sicherung

Die SQLite-Datei im Volume enthält alle Daten – siehe [Sichern und
Wiederherstellen](server-installation.md#sichern-und-wiederherstellen). Behandle Sicherungen und `.env` wie die
Tokens selbst.

- Was die Weboberfläche zum Herunterladen ausgibt, ist immer mit einem Passwort verschlüsselt (AES-256-GCM,
  PBKDF2-HMAC-SHA256 mit 600.000 Runden, mindestens 10 Zeichen). Ein unverschlüsselter Download ist nicht vorgesehen.
- Die täglichen Sicherungen in `/data/backups` sind nicht verschlüsselt, wie die Datenbank im selben Volume. Wer das
  Volume lesen kann, kann beides lesen.
- Heruntergeladene Sicherungen enthalten personenbezogene Daten; ihre Aufbewahrung und Löschung liegt bei dir. Nach
  Ablauf der Aufbewahrungsfristen gelöschte Meldungen stecken weiter in älteren Sicherungen.
- Tokens, Passwörter und Schlüssel aus der `.env` sind in keiner Sicherung enthalten.

## Sicherheitslücken melden

Bitte nicht öffentlich als Issue, sondern vertraulich an die auf [notiflag.de](https://notiflag.de) genannte
Kontaktadresse.
