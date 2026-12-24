---
id: entra-id
title: Entra ID / Microsoft 365
seo_title: Notiflag mit Entra ID verbinden – Doku
description: App-Registrierung für Entra ID anlegen, welche Rechte Notiflag bekommt und warum, und die Anmeldung der Windows-Clients ohne Rückfrage testen.
lang: de
slug: entra-id
order: 19
---

# Entra ID / Microsoft 365

Für Kunden ohne lokales AD (Cloud-only) und für Hybrid-Umgebungen: Meldungen gehen an Entra-Gruppen und einzelne
Entra-Benutzer, so wie mit [Active Directory](active-directory.md) an AD-Gruppen. Ab Version 0.9.0, Server und Client.

Dafür braucht Notiflag eine **App-Registrierung im Tenant des Kunden**. Jeder Kunde hat seine eigene; es gibt keine
gemeinsame App des Herstellers. Der private Schlüssel des Servers bleibt auf dem Server.

## Welche Rechte und warum

| Recht | Art | Wofür |
|---|---|---|
| `GroupMember.Read.All` | Anwendung, nur lesend | Mitglieder der Gruppen lesen, die als Empfänger verwendet werden (auch verschachtelt) |
| `User.Read.All` | Anwendung, nur lesend | Benutzer als Empfänger suchen, Namen von Benutzern und Gruppenmitgliedern anzeigen |
| `notiflag.client` | delegiert, eigene API | Der Windows-Client weist dem Server nach, wer angemeldet ist |
| `openid`, `profile`, `offline_access`, `User.Read` | delegiert, Microsoft Graph | Anmeldung ohne Rückfrage: Windows fordert diese Grundrechte bei jedem Token mit an. Der Client liest damit keine Daten. |

Nichts davon ist schreibend.

Apps, die mit einer Version des Skripts vor Dezember 2026 angelegt wurden, haben zusätzlich `Device.Read.All`
(Anwendung). Notiflag braucht es nicht mehr. Das Skript entfernt nie etwas; von Hand: Entra Admin Center →
*App-Registrierungen* → Notiflag → *API-Berechtigungen* → bei `Device.Read.All` *…* → *Berechtigung entfernen*, und
das Widerrufen der Administratorzustimmung für dieses Recht bestätigen, falls gefragt. Für alle Rechte erteilt das Skript den Admin-Consent für alle Benutzer des Tenants, sonst
käme bei jedem Benutzer eine Rückfrage. Mit `-ServiceHealth` kommt `ServiceHealth.Read.All` dazu, dann nutzt auch die
[Microsoft-365-Störungsabfrage](monitoring.md) diese App.

## App anlegen

Als **Globaler Administrator** oder **Administrator für privilegierte Rollen**, in einer normalen PowerShell (keine
Admin-Shell nötig):

```powershell
# einmalig: beide Module werden gebraucht
Install-Module Microsoft.Graph.Applications, Microsoft.Graph.Identity.SignIns -Scope CurrentUser

Unblock-File .\New-NotiflagEntraApp.ps1
.\New-NotiflagEntraApp.ps1 -TenantId <Mandanten-ID> -CertificatePath .\entra-cert.cer
```

- Das Skript liegt im Repository unter `scripts/New-NotiflagEntraApp.ps1` und bei jedem
  [Release](https://github.com/GerryCrooked/notiflag/releases/latest), ebenso `setup-entra.sh`.
- `-CertificatePath` ist das **öffentliche** Zertifikat, das `scripts/setup-entra.sh` auf dem Server erzeugt. Ohne den
  Parameter lädst du es später im Portal unter *Zertifikate & Geheimnisse* hoch.
- Am Ende gibt das Skript die Werte für die `.env` und einen Testbefehl aus.
- Bei der Ausführungsrichtlinie `RemoteSigned` reicht `Unblock-File`. `Set-ExecutionPolicy -Scope Process Bypass`
  hilft nicht, wenn eine Gruppenrichtlinie die Richtlinie vorgibt.

### Bestehende App ergänzen

Bricht ein Lauf ab, oder bringt eine neuere Version des Skripts weitere Einstellungen mit, ergänzt derselbe Aufruf mit
`-ClientId` die vorhandene App:

```powershell
.\New-NotiflagEntraApp.ps1 -TenantId <Mandanten-ID> -ClientId <Anwendungs-ID>
```

Jeder Schritt prüft zuerst und ergänzt nur, was fehlt; entfernt wird nichts. Eine zweite App mit demselben Namen legt
das Skript nicht an.

## Server einrichten

Auf dem Notiflag-Server, im Ordner mit `compose.yaml`, als root:

```sh
sh scripts/setup-entra.sh      # im Repository; neben compose.yaml: sh setup-entra.sh
```

Das Skript legt `entra/entra.pem` (privater Schlüssel und Zertifikat, nur für den Container lesbar) und
`entra/entra.cer` (öffentliches Zertifikat) an und bindet die PEM-Datei schreibgeschützt nach
`/run/secrets/entra.pem` ein. `entra.cer` kommt auf den Windows-PC für `-CertificatePath`. Dann in der `.env`:

```sh
ENTRA_ENABLED=yes
ENTRA_TENANT_ID=<Mandanten-ID>
ENTRA_CLIENT_ID=<Anwendungs-ID>
# optional: ENTRA_SYNC_MINUTES=15 (5–1440), ENTRA_CERT_PATH=/run/secrets/entra.pem
```

Gibt es schon eine `compose.override.yaml`, ändert das Skript sie nicht und schreibt die Einbindung in eine eigene
`compose.entra.yaml`. Dann alle Dateien beim Start nennen (`docker compose -f compose.yaml -f compose.override.yaml -f
compose.entra.yaml up -d`) oder die Zeile in die vorhandene Datei übernehmen. Setzt die Override-Datei ein eigenes
Image, läuft dieses statt des gewünschten. Vor dem Start prüfen, mit denselben `-f`-Angaben:

```sh
docker compose config | grep -E 'entra.pem|image:'
```

Die Ausgabe muss die Einbindung **und** das gewünschte Image zeigen (mindestens 0.9.0).

Fehlt die Datei im Container, bricht der Server den Start mit einer Meldung zu `ENTRA_CERT_PATH` ab.

Ein Client-Secret gibt es für Entra nicht, nur das Zertifikat.

Nach `docker compose up -d` in der Weboberfläche **Einstellungen → Verbindungen → Entra ID → Verbindung testen**. Ein Fehler
erscheint mit dem vollständigen Text von Microsoft samt `AADSTS`-Code. Die häufigsten:

| Meldung | Ursache |
|---|---|
| `AADSTS700027` | `entra.cer` ist in der App noch nicht hochgeladen, oder es ist ein anderes |
| `AADSTS700016` | `ENTRA_CLIENT_ID` gehört nicht zu diesem Tenant |
| `Insufficient privileges` | Der Admin-Consent fehlt |

## Clients vorbereiten

- Client ab 0.9.0 auf PCs, die in Entra eingebunden sind (*Entra-joined*; *hybrid joined* sollte ebenso gehen, ist aber noch nicht getestet).
- `SERVERURL` muss mit **`https://`** beginnen und das Zertifikat für Windows vertrauenswürdig sein, zum Beispiel
  `msiexec /i Notiflag.msi SERVERURL=https://status.example.com CLIENTTOKEN=… /qn`. Ausgenommen ist nur
  `http://127.0.0.1` bzw. `http://localhost`. Der Server selbst spricht HTTP, davor gehört ein
  [Reverse-Proxy](server-installation.md#https-reverse-proxy).
- Die Seite **Computer** zeigt je PC *Entra ID geprüft*, *keine Entra-Anmeldung* oder *Client zu alt*.

## Empfänger wählen

Überall, wo Empfänger gesetzt werden – Meldung, Regel, Quelle, Benachrichtigungsgruppe, stiller Alarm –, gibt es die
Arten **Entra-Gruppe** und **Entra-Benutzer**: mindestens zwei Zeichen des Namens tippen und Treffer anhaken.

- Mitglieder verwendeter Gruppen liest der Server sofort und dann alle `ENTRA_SYNC_MINUTES`, auch über verschachtelte
  Gruppen. Andere Gruppen liest er nicht.
- Entra-Gruppen können auch bestimmen, **wer einen stillen Alarm auslöst** und wer ihn dann bekommt, siehe
  [Regeln](stiller-alarm.md#regeln-andere-empfänger-je-nach-auslöser).
- Ist Microsoft nicht erreichbar, gelten die zuletzt bekannten Mitglieder weiter; die Einstellungen zeigen dann *Veraltet*.
- Bekommt jemand eine Meldung nicht: **Einstellungen → Verbindungen → Entra ID → Mitglieder** zeigt, wen eine Gruppe erreicht
  und an welchem Computer das Konto zuletzt geprüft wurde.

## Wie der Client sich ausweist

Der Windows-Client holt über den Web Account Manager von Windows **ohne Rückfrage** ein Token für das angemeldete
Konto: Scope `api://<Anwendungs-ID>/notiflag.client`, im Tenant des Rechners (aus der Entra-Einbindung), im
v2.0-Modus. Das Token liegt nur im Speicher und geht im Header `X-Notiflag-Identity` an den Server. Der Server prüft
Signatur, Aussteller, Tenant, Zielgruppe, ausstellende App und Scope; erst dann treffen `entra-*`-Empfänger. Ein Rechner
ohne gültiges Token bekommt weiter alle anderen Meldungen.

Der Client braucht dafür nichts zusätzlich, auch nicht die Visual-C++-Laufzeit.

## Keine Gerätegruppen

Entra-Gerätegruppen (z. B. Intune-Gruppen) sind als Empfänger **nicht** möglich. Dafür bräuchte der Server eine von
Microsoft signierte Geräte-ID. Das Token, das Windows dem Client ausstellt, enthält keine (`deviceid` ist bei Microsoft
eine eingeschränkte Claim und lässt sich nicht als optionale Claim anfordern; getestet mit Windows 11, Entra-joined,
Dezember 2026). Eine Geräte-ID, die der Client nur selbst meldet, nimmt der Server bewusst nicht an: Sonst könnte sich
jeder Rechner in jede Gerätegruppe einreihen.

Stattdessen:

- **Benutzergruppen**: Wer an den Geräten arbeitet, steht meist schon in einer Gruppe (z. B. „Vertrieb“ statt
  „Laptops Vertrieb“). Dynamische Benutzergruppen bilden Abteilungen oder Standorte automatisch ab.
- **Computer nach Namen**: `host:NB-VERTRIEB-*`, wenn die Gerätenamen einem Schema folgen (Autopilot-Namensvorlage).

## Anmeldung der Clients testen

Auf einem PC, der in Entra eingebunden ist (`dsregcmd /status`: `AzureAdJoined : YES` und `AzureAdPrt : YES`), als
normaler Benutzer:

```
notiflag-client.exe --entra-test <Anwendungs-ID>
```

Der Client zeigt einen Bericht und schreibt ihn nach `%LOCALAPPDATA%\Notiflag\entra-test.txt`. Er enthält nur IDs,
kein Token. Die erste Zeile sagt, ob der Server das Token annehmen würde (`Result: YES`). Nur registrierte Geräte (*WorkplaceJoined*) haben kein Primary Refresh Token, dort klappt die Anmeldung
ohne Rückfrage nicht.
