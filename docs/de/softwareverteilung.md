---
id: software-deployment
title: Softwareverteilung
seo_title: Notiflag-Client verteilen: Intune, SCCM, Ivanti, Chocolatey
description: Den Notiflag-Client mit Intune, Configuration Manager, Ivanti, ManageEngine, PDQ, Chocolatey oder baramundi verteilen, aktualisieren und entfernen.
lang: de
slug: softwareverteilung
order: 18
---

# Softwareverteilung

Der Notiflag-Client ist eine normale MSI und lässt sich mit jedem Werkzeug verteilen, das MSIs still installiert. Hier
stehen die Werte, die alle brauchen, und danach die Schritte für die verbreiteten Systeme. Für Gruppenrichtlinien siehe
[Windows-Client](windows-client.md#gruppenrichtlinie-gpo).

> **Was getestet ist:** MSI, MST, Chocolatey-Paket und Erkennungsskript installieren, aktualisieren und entfernen wir bei jedem
> Build automatisch auf Windows. Die Schritte in den anderen Systemen stammen aus der
> verlinkten Hersteller-Doku und sind **nicht in diesen Systemen getestet**. Für baramundi konnten wir auch die
> Hersteller-Doku nicht lesen. Stand: 08.12.2026.

## Werte für jedes System

Lade in Notiflag unter **Computer → Installieren → Paket für diesen Server herunterladen** das ZIP und entpacke es in einen eigenen
Ordner je Version. `install.cmd` enthält Adresse und Client-Token deines Servers, das Paket gehört also nur an interne Orte.

| Angabe | Wert |
|---|---|
| Installation | `install.cmd` |
| oder direkt | `msiexec /i Notiflag.msi SERVERURL=https://status.example.com CLIENTTOKEN=<CLIENT_TOKEN> /qn /norestart` |
| oder mit MST | `msiexec /i Notiflag.msi TRANSFORMS=Notiflag.mst /qn /norestart`; die MST liegt im Paket (ab Version 0.8.0) |
| Deinstallation | `uninstall.cmd` aus **demselben** Versionsordner |
| Kontext | Computer/System, 64 Bit; es muss niemand angemeldet sein |
| Erfolg | `0`; `3010` heißt: erfolgreich, Neustart nötig |
| Erkennung, einfach | Datei `C:\Program Files\Notiflag\notiflag-client.exe` ist vorhanden |
| Erkennung mit Version | [`detect-notiflag.ps1`](https://github.com/GerryCrooked/notiflag/blob/main/deploy/detect-notiflag.ps1) oder installierte Software `Notiflag` ab der gewünschten Version. Ab 0.8.0 trägt auch die Datei `notiflag-client.exe` die Version der MSI |

### Erkennung und Version

- **Die einfache Erkennung reicht für die erste Verteilung.** Updates erkennt sie nicht, weil die Datei schon da ist.
- **Für Updates** trage im Skript `detect-notiflag.ps1` bei `$MinimumVersion` die Version der neuen MSI ein.
- **Version herausfinden:** Die MSI hat eine eigene Version, nicht die des Servers. Installiere sie auf einem Test-PC; die Version
  steht dann in der Liste der installierten Apps, und das Skript gibt sie aus.
- **Nicht nach dem ProductCode erkennen:** Er ändert sich mit jedem Build. Sobald ein PC eine neuere Version hat, gilt die
  ältere als fehlend und das System versucht, sie wieder zu installieren.

### Aktualisieren, umstellen, entfernen

- **Update:** neue MSI verteilen. Sie ersetzt die alte Version und behält Adresse und Token. Nicht vorher deinstallieren,
  sonst gehen diese Werte verloren.
- **Server oder Token ändern:** Installation mit den neuen Werten noch einmal ausführen. Die Erkennung darf sie dabei nicht
  überspringen.
- **Entfernen:** `uninstall.cmd` braucht die MSI, die installiert ist. Mit einer anderen Version meldet `msiexec` den
  Fehler `1605`.

Verteile immer zuerst an einen Test-PC. Er muss in Notiflag unter **Computer** erscheinen und eine Testmeldung zeigen.

## Microsoft Intune

Nimm eine **Win32-App**. Eine branchenspezifische App (LOB) passt nicht: Dort erlaubt Microsoft
[nur ein Befehlszeilenargument](https://learn.microsoft.com/en-us/intune/app-management/deployment/add-lob-windows), Notiflag
braucht zwei.

1. Paketordner mit dem [Win32 Content Prep Tool](https://learn.microsoft.com/en-us/intune/app-management/deployment/create-win32-package)
   umwandeln:

   ```bat
   IntuneWinAppUtil -c C:\Pakete\Notiflag -s install.cmd -o C:\Pakete\Ausgabe -q
   ```

2. In Intune eine [Windows-App (Win32)](https://learn.microsoft.com/en-us/intune/app-management/deployment/add-win32)
   anlegen und die `.intunewin`-Datei hochladen.
3. Installationsbefehl `install.cmd`, Deinstallationsbefehl `uninstall.cmd`, Installationsverhalten **System**.
4. Erkennung: eigenes Skript `detect-notiflag.ps1`, **nicht** als 32-Bit-Prozess ausführen.
5. Als **erforderlich** einer Testgruppe zuweisen, danach allen.

**Update:** neue Win32-App anlegen und die alte unter *Ablösung* eintragen, *Vorherige Version deinstallieren* auf **Nein**.

## Microsoft Configuration Manager (SCCM/MECM)

Nach der Anleitung [Anwendungen erstellen](https://learn.microsoft.com/en-us/intune/configmgr/apps/deploy-use/create-applications):

1. Versionsordner auf eine Freigabe legen, die der Standortserver lesen kann.
2. Anwendung anlegen, Angaben **manuell** eintragen. Bereitstellungstyp: **Skriptinstallationsprogramm**.
3. Installationsprogramm `install.cmd`, Deinstallationsprogramm `uninstall.cmd`.
4. Erkennungsmethode: eigenes PowerShell-Skript mit dem Inhalt von `detect-notiflag.ps1`.
5. Installationsverhalten **Für System installieren**, Anmeldung: **unabhängig davon, ob ein Benutzer angemeldet ist**.
   Voreingestellt ist „nur bei angemeldetem Benutzer“.
6. Inhalt verteilen und für eine Testsammlung bereitstellen.

## Ivanti Endpoint Manager

Nach den Anleitungen [Paket verteilen](https://help.ivanti.com/ld/help/en_US/LDMS/10.0/Windows/swd-t-distribute-a-package.htm)
und [MSI-Pakete](https://help.ivanti.com/ld/help/en_US/LDMS/10.0/Windows/swd-c-msi.htm):

1. **Tools → Distribution → Distribution Packages**, unter **New** ein MSI-Paket anlegen. Hauptdatei: `Notiflag.msi`.
2. Unter **Install/Uninstall options** die Option **Quiet mode, no user interaction** wählen.
3. Dort im Feld **Command line**:

   ```text
   SERVERURL=https://status.example.com CLIENTTOKEN=<CLIENT_TOKEN>
   ```

4. Unter **Tools → Distribution → Scheduled tasks** eine Aufgabe mit dem Paket anlegen und Test-PCs hineinziehen.

Fehler `1603` bei der ersten Installation heißt meist: Adresse oder Token fehlt.

**Ivanti DSM** ist ein anderes Produkt. Dort nimmt der Assistent
[MSI-Paket](https://help.ivanti.com/iv/help/en_US/DSM/vNow/Aufgaben/N_AUF_SWV_PKE_MSI_PaketInProjektAufnehmen.htm) die
`Notiflag.msi` auf; `SERVERURL` und `CLIENTTOKEN` müssen als MSI-Eigenschaften oder mit der
fertigen `Notiflag.mst` mitgegeben werden.

## ManageEngine Endpoint Central

Nach der Anleitung [Paket für Windows anlegen](https://www.manageengine.com/products/desktop-central/help/software-deployment/create-software-packages-windows.html):

1. **Software Deployment → Package Creation → Packages → Add Package → Windows**.
2. Pakettyp **MSI/MSP**, `Notiflag.msi` hochladen oder von der Freigabe wählen.
3. Unter **MSI/MSP Properties**, mit Leerzeichen getrennt:

   ```text
   SERVERURL=https://status.example.com CLIENTTOKEN=<CLIENT_TOKEN>
   ```

   Einen ganzen `msiexec`-Befehl nimmt dieser Pakettyp nicht an.
4. Paket speichern und an Test-PCs verteilen. Für die Deinstallation verwendet Endpoint Central dieselbe MSI.

## PDQ Deploy und PDQ Connect

**PDQ Deploy**, nach der Anleitung [Paket anlegen](https://docs.pdq.com/current-version/Deploy/package.htm):

1. Neues Paket mit einem **Install**-Schritt, **Install File**: `Notiflag.msi`.
2. Unter **Parameters**: `SERVERURL=https://status.example.com CLIENTTOKEN=<CLIENT_TOKEN>`
3. In den **MSI Options** **Quiet** wählen. Die Rückgabewerte `1641` und `3010` gelten schon als Erfolg.

**PDQ Connect:** [eigenes Paket](https://connect.pdq.com/hc/en-us/articles/9015832568987-Custom-Packages) mit einem
Install-Schritt, `Notiflag.msi` anhängen, dieselben Parameter. Diese Hilfeseite konnten wir nur in Auszügen lesen.

## Chocolatey

Wir liefern die [Paketquelle](https://github.com/GerryCrooked/notiflag/tree/main/deploy/chocolatey) mit. Daraus baust du
ein Paket für dein [internes Repository](https://docs.chocolatey.org/en-us/features/host-packages/). Im öffentlichen
Chocolatey-Repository gibt es Notiflag nicht.

1. `Notiflag.msi` aus der Weboberfläche laden und den Ordner `deploy/chocolatey` aus dem Repository holen.
2. Auf einem Windows-PC mit Chocolatey bauen. Die Version übernimmt das Skript aus der MSI:

   ```powershell
   .\build.ps1 -Msi C:\Temp\Notiflag.msi
   ```

3. Die erzeugte `.nupkg`-Datei in dein Repository oder auf eine Freigabe legen. Sie enthält weder Adresse noch Token.
4. Installieren, aktualisieren, entfernen:

   ```powershell
   choco install notiflag-client -y --source <REPOSITORY> --params "'/ServerUrl:https://status.example.com /ClientToken:<CLIENT_TOKEN>'"
   choco upgrade notiflag-client -y --source <REPOSITORY>
   choco uninstall notiflag-client -y
   ```

Chocolatey kann die Parameter samt Token in sein Log auf dem PC schreiben. Der Client-Token erlaubt nur das Lesen von
Meldungen.

**winget:** Notiflag ist nicht im öffentlichen winget-Katalog. Nimm dafür eines der anderen Systeme.

## baramundi Management Suite

1. Versionsordner auf die Freigabe legen, aus der die bMS installiert.
2. Windows-Anwendung anlegen und die [Werte für jedes System](#werte-für-jedes-system) eintragen.
3. Erkennung über die Datei oder über die installierte Software `Notiflag` mit Version.
4. Job mit der Installation anlegen, einem Test-PC zuweisen, danach der Gruppe.

Feldnamen können abweichen, siehe [baramundi-Dokumentation](https://docs.baramundi.com/).

## RMM-Werkzeuge für Dienstleister

**Jeder Kunde hat eigene Werte.** Nimm für jeden Kunden Adresse und Client-Token seines eigenen Notiflag-Servers und verteile ein
Paket nie an den falschen Kunden.

**NinjaOne**, nach der Anleitung [Install Application](https://www.ninjaone.com/docs/endpoint-management/scripting-and-automation/install-application-automations/)
(nur in Auszügen gelesen):

1. **Administration → Library → Automation**, eine Installation anlegen und `Notiflag.msi` hochladen.
2. Parameter: `SERVERURL=https://status.example.com CLIENTTOKEN=<CLIENT_TOKEN>`. Die stillen Schalter ergänzt NinjaOne selbst.
3. Auf einem Test-PC ausführen, danach über die Richtlinie des Kunden planen.

**Datto RMM**, nach den Anleitungen [Komponente anlegen](https://rmm.datto.com/help/en/Content/3NEWUI/Automation/Components/CreateAComponent.htm)
und [Skripte](https://rmm.datto.com/help/en/Content/3NEWUI/Automation/Components/Scripting.htm):

1. Komponente der Kategorie **Applications** anlegen und `Notiflag.msi` unter **Files** anhängen.
2. Als Batch-Skript:

   ```bat
   @echo off
   msiexec /i Notiflag.msi SERVERURL=https://status.example.com CLIENTTOKEN=<CLIENT_TOKEN> /qn /norestart
   exit /b %ERRORLEVEL%
   ```

**Atera, N-able, Tactical RMM und andere:** die MSI oder `install.cmd` als System ausführen, mit den
[Werten für jedes System](#werte-für-jedes-system).

## Action1

Nach der Anleitung [Installation anpassen](https://www.action1.com/documentation/customize-package-installation/) (nur in
Auszügen gelesen): eigenes Paket mit `Notiflag.msi` anlegen und in der Version unter **Installation** bei **Silent install
switches** eintragen:

```text
/qn /norestart SERVERURL=https://status.example.com CLIENTTOKEN=<CLIENT_TOKEN>
```

## ACMP (Aagon)

Nach der Anleitung [Windows-Paket erstellen](https://doc.aagon.com/bin/view/ACMP/67/ACMP-Solutions/Client%20Commands/Client%20Command%20erstellen/Paket%20Wizard/Windows%20Paket%20erstellen/):

1. Im Paket-Wizard den Installationstyp **MSI/MSP Dateien** wählen und `Notiflag.msi` hinzufügen.
2. Auf der letzten Seite bei den MSI-Eigenschaften `SERVERURL` und `CLIENTTOKEN` setzen.

Der Wizard nimmt laut Anleitung Transformationsdateien nur im CSV-Format, die `Notiflag.mst` passt dort also nicht. Ob er neue
Eigenschaften zulässt, konnten wir nicht prüfen. Falls nicht, führe `install.cmd` über ein Client Command aus.

## opsi

Nach der Anleitung [Eigene Software einbinden](https://docs.opsi.org/opsi-docs-de/4.3/clients/windows-client/softwareintegration.html):
ein opsi-Produkt anlegen, `Notiflag.msi` neben das Skript legen und in `setup.opsiscript` im Abschnitt
`[Winbatch_install]` eintragen:

```text
msiexec /i "%ScriptPath%\Notiflag.msi" SERVERURL=https://status.example.com CLIENTTOKEN=<CLIENT_TOKEN> /qn /norestart
```

Danach mit `opsi-makepackage` bauen und mit `opsi-package-manager -i` auf dem Server installieren.

## Andere Systeme

Für HCL BigFix, Tanium, Omnissa Workspace ONE und Matrix42 Empirum haben wir keine eigene
Anleitung. Können sie eine MSI oder ein Skript als System ausführen, genügen die
[Werte für jedes System](#werte-für-jedes-system).
