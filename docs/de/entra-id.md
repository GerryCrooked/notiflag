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

Für Kunden ohne lokales AD (Cloud-only) und für Hybrid-Umgebungen: Meldungen gehen an Entra-Gruppen, einzelne
Entra-Benutzer und Entra-Gerätegruppen, so wie mit [Active Directory](active-directory.md) an AD-Gruppen.

Dafür braucht Notiflag eine **App-Registrierung im Tenant des Kunden**. Jeder Kunde hat seine eigene; es gibt keine
gemeinsame App des Herstellers. Der private Schlüssel des Servers bleibt auf dem Server.

## Welche Rechte und warum

| Recht | Art | Wofür |
|---|---|---|
| `GroupMember.Read.All` | Anwendung, nur lesend | Mitglieder der Gruppen lesen, die als Empfänger verwendet werden (auch verschachtelt) |
| `User.Read.All` | Anwendung, nur lesend | Benutzer der Sitzung zuordnen, auch bei Hybrid-Konten (`onPremisesSecurityIdentifier`) |
| `Device.Read.All` | Anwendung, nur lesend | Geräte in Gerätegruppen ihren Geräte-IDs zuordnen |
| `notiflag.client` | delegiert, eigene API | Der Windows-Client weist dem Server nach, wer angemeldet ist |
| `openid`, `profile`, `offline_access`, `User.Read` | delegiert, Microsoft Graph | Anmeldung ohne Rückfrage: Windows fordert diese Grundrechte bei jedem Token mit an. Der Client liest damit keine Daten. |

Nichts davon ist schreibend. Für alle Rechte erteilt das Skript den Admin-Consent für alle Benutzer des Tenants, sonst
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

- Das Skript liegt im Repository unter `scripts/New-NotiflagEntraApp.ps1`.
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

## Gerätegruppen

`entra-device-group:` braucht eine **von Microsoft signierte** Geräte-ID im Token des Clients. Im Token, das Windows
für die eigene App ausstellt, fehlt die Claim `deviceid` bisher (getestet mit Windows 11, Entra-joined, Dezember 2026),
und Microsoft führt `deviceid` als eingeschränkte Claim, die sich nicht als optionale Claim anfordern lässt.

Deshalb treffen Gerätegruppen derzeit **keinen** Client. Eine Geräte-ID, die der Client nur selbst meldet, nimmt der
Server bewusst nicht an: Sonst könnte sich jeder Rechner in jede Gerätegruppe einreihen. Für gezielte Meldungen an
Geräte bleiben Benutzergruppen und Computer nach Namen (`host:`).

## Anmeldung der Clients testen

Auf einem PC, der in Entra eingebunden ist (`dsregcmd /status`: `AzureAdJoined : YES` und `AzureAdPrt : YES`), als
normaler Benutzer:

```
notiflag-client.exe --entra-test <Anwendungs-ID>
```

Der Client zeigt einen Bericht und schreibt ihn nach `%LOCALAPPDATA%\Notiflag\entra-test.txt`. Er enthält nur IDs,
kein Token. Nur registrierte Geräte (*WorkplaceJoined*) haben kein Primary Refresh Token, dort klappt die Anmeldung
ohne Rückfrage nicht.
