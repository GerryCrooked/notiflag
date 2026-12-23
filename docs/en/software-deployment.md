---
id: software-deployment
title: Software deployment
seo_title: Deploy the Notiflag client: Intune, SCCM, Ivanti, Chocolatey
description: Deploy, update and remove the Notiflag client with Intune, Configuration Manager, Ivanti, ManageEngine, PDQ, Chocolatey or baramundi.
lang: en
slug: software-deployment
order: 18
---

# Software deployment

The Notiflag client is a normal MSI and can be rolled out with any tool that installs MSIs silently. This page lists the
values every tool needs, then the steps for the common ones. For Group Policy see
[Windows client](windows-client.md#group-policy).

> **What is tested:** with every build we automatically install, update and remove the MSI (also with the MST) and the Chocolatey package on
> Windows and run the detection script. The steps in the other tools come from the
> linked vendor documentation and are **not tested in those products**. For baramundi we could not read the vendor
> documentation either. As of December 8, 2026.

## Values for every tool

In Notiflag, download the ZIP under **Computers → Install → Download the package for this server** and unpack it into one folder per
version. `install.cmd` contains your server's address and client token, so keep the package in internal places.

| Setting | Value |
|---|---|
| Install | `install.cmd` |
| or directly | `msiexec /i Notiflag.msi SERVERURL=https://status.example.com CLIENTTOKEN=<CLIENT_TOKEN> /qn /norestart` |
| or with the MST | `msiexec /i Notiflag.msi TRANSFORMS=Notiflag.mst /qn /norestart`; the MST is in the package (from version 0.8.0) |
| Uninstall | `uninstall.cmd` from **the same** version folder |
| Context | computer/system, 64-bit; nobody needs to be signed in |
| Success | `0`; `3010` means successful, restart required |
| Detection, simple | file `C:\Program Files\Notiflag\notiflag-client.exe` exists |
| Detection with version | [`detect-notiflag.ps1`](https://github.com/GerryCrooked/notiflag/blob/main/deploy/detect-notiflag.ps1), or installed software `Notiflag` in at least the version you want. From 0.8.0 the file `notiflag-client.exe` carries the version of the MSI too |

### Detection and version

- **Simple detection is enough for the first rollout.** It does not notice updates, because the file is already there.
- **For updates**, set `$MinimumVersion` in `detect-notiflag.ps1` to the version of the new MSI.
- **Find the version:** the MSI has its own version, not the server's. Install it on a test PC; the version is then in the
  list of installed apps, and the script prints it.
- **Do not detect by ProductCode:** it changes with every build. As soon as a PC has a newer version, the older one counts as
  missing and the tool tries to install it again.

### Update, switch over, remove

- **Update:** deploy the new MSI. It replaces the old version and keeps address and token. Do not uninstall first, that
  would lose those values.
- **Change server or token:** run the installation again with the new values. Make sure detection does not skip it.
- **Remove:** `uninstall.cmd` needs the MSI that is installed. With a different version `msiexec` returns error `1605`.

Always deploy to a test PC first. It must appear in Notiflag under **Computers** and show a test message.

## Microsoft Intune

Use a **Win32 app**. A line-of-business app does not fit: Microsoft allows
[only one command-line argument](https://learn.microsoft.com/en-us/intune/app-management/deployment/add-lob-windows) there,
and Notiflag needs two.

1. Convert the package folder with the
   [Win32 Content Prep Tool](https://learn.microsoft.com/en-us/intune/app-management/deployment/create-win32-package):

   ```bat
   IntuneWinAppUtil -c C:\Packages\Notiflag -s install.cmd -o C:\Packages\Output -q
   ```

2. In Intune, create a [Windows app (Win32)](https://learn.microsoft.com/en-us/intune/app-management/deployment/add-win32)
   and upload the `.intunewin` file.
3. Install command `install.cmd`, uninstall command `uninstall.cmd`, install behavior **System**.
4. Detection: custom script `detect-notiflag.ps1`, **not** run as a 32-bit process.
5. Assign it as **required** to a test group, then to everyone.

**Update:** create a new Win32 app and add the old one under *Supersedence*, with *Uninstall previous version* set to **No**.

## Microsoft Configuration Manager (SCCM/MECM)

Following [Create applications](https://learn.microsoft.com/en-us/intune/configmgr/apps/deploy-use/create-applications):

1. Put the version folder on a share the site server can read.
2. Create an application and specify the information **manually**. Deployment type: **Script Installer**.
3. Installation program `install.cmd`, uninstall program `uninstall.cmd`.
4. Detection method: custom PowerShell script with the content of `detect-notiflag.ps1`.
5. Installation behavior **Install for system**, logon requirement **Whether or not a user is logged on**. The default is
   "Only when a user is logged on".
6. Distribute the content and deploy to a test collection.

## Ivanti Endpoint Manager

Following [Distribute a package](https://help.ivanti.com/ld/help/en_US/LDMS/10.0/Windows/swd-t-distribute-a-package.htm) and
[Using MSI distribution packages](https://help.ivanti.com/ld/help/en_US/LDMS/10.0/Windows/swd-c-msi.htm):

1. **Tools → Distribution → Distribution Packages**, create an MSI package under **New**. Primary file: `Notiflag.msi`.
2. Under **Install/Uninstall options**, select **Quiet mode, no user interaction**.
3. In the **Command line** field there:

   ```text
   SERVERURL=https://status.example.com CLIENTTOKEN=<CLIENT_TOKEN>
   ```

4. Under **Tools → Distribution → Scheduled tasks**, create a task with the package and drag test PCs onto it.

Error `1603` on the first installation usually means that the address or token is missing.

**Ivanti DSM** is a different product. Its
[MSI package wizard](https://help.ivanti.com/iv/help/en_US/DSM/vNow/Aufgaben/N_AUF_SWV_PKE_MSI_PaketInProjektAufnehmen.htm)
takes `Notiflag.msi`; `SERVERURL` and `CLIENTTOKEN` have to be passed as MSI properties or with the ready-made
`Notiflag.mst`.

## ManageEngine Endpoint Central

Following [Manual package creation for Windows](https://www.manageengine.com/products/desktop-central/help/software-deployment/create-software-packages-windows.html):

1. **Software Deployment → Package Creation → Packages → Add Package → Windows**.
2. Package type **MSI/MSP**, upload `Notiflag.msi` or select it from the share.
3. Under **MSI/MSP Properties**, separated by a space:

   ```text
   SERVERURL=https://status.example.com CLIENTTOKEN=<CLIENT_TOKEN>
   ```

   This package type does not accept a whole `msiexec` command.
4. Save the package and deploy it to test PCs. Endpoint Central uses the same MSI to uninstall.

## PDQ Deploy and PDQ Connect

**PDQ Deploy**, following [Creating a new package](https://docs.pdq.com/current-version/Deploy/package.htm):

1. New package with an **Install** step, **Install File**: `Notiflag.msi`.
2. Under **Parameters**: `SERVERURL=https://status.example.com CLIENTTOKEN=<CLIENT_TOKEN>`
3. Select **Quiet** in the **MSI Options**. Exit codes `1641` and `3010` already count as success.

**PDQ Connect:** a [custom package](https://connect.pdq.com/hc/en-us/articles/9015832568987-Custom-Packages) with an install
step, attach `Notiflag.msi`, same parameters. We could only read excerpts of that help page.

## Chocolatey

We provide the [package source](https://github.com/GerryCrooked/notiflag/tree/main/deploy/chocolatey). You build a package
from it for your [internal repository](https://docs.chocolatey.org/en-us/features/host-packages/). Notiflag is not in the
public Chocolatey repository.

1. Download `Notiflag.msi` from the web UI and get the folder `deploy/chocolatey` from the repository.
2. Build on a Windows PC with Chocolatey. The script takes the version from the MSI:

   ```powershell
   .\build.ps1 -Msi C:\Temp\Notiflag.msi
   ```

3. Put the resulting `.nupkg` file into your repository or on a share. It contains neither address nor token.
4. Install, update, remove:

   ```powershell
   choco install notiflag-client -y --source <REPOSITORY> --params "'/ServerUrl:https://status.example.com /ClientToken:<CLIENT_TOKEN>'"
   choco upgrade notiflag-client -y --source <REPOSITORY>
   choco uninstall notiflag-client -y
   ```

Chocolatey may write the parameters including the token to its log on the PC. The client token only allows reading
messages.

**winget:** Notiflag is not in the public winget catalogue. Use one of the other tools.

## baramundi Management Suite

1. Put the version folder on the share the bMS installs from.
2. Create a Windows application with the [values for every tool](#values-for-every-tool).
3. Detect by the file or by the installed software `Notiflag` with its version.
4. Create a job with the installation, assign it to a test PC, then to the group.

Field names may differ, see the [baramundi documentation](https://docs.baramundi.com/).

## RMM tools for service providers

**Every customer has their own values.** For each customer, use the address and client token of their own Notiflag server,
and never deploy a package to the wrong customer.

**NinjaOne**, following [Install Application](https://www.ninjaone.com/docs/endpoint-management/scripting-and-automation/install-application-automations/)
(we could only read excerpts):

1. **Administration → Library → Automation**, create an installation and upload `Notiflag.msi`.
2. Parameters: `SERVERURL=https://status.example.com CLIENTTOKEN=<CLIENT_TOKEN>`. NinjaOne adds the silent switches itself.
3. Run it on a test PC, then schedule it through the customer's policy.

**Datto RMM**, following [Creating a component](https://rmm.datto.com/help/en/Content/3NEWUI/Automation/Components/CreateAComponent.htm)
and [Scripting](https://rmm.datto.com/help/en/Content/3NEWUI/Automation/Components/Scripting.htm):

1. Create a component of the category **Applications** and attach `Notiflag.msi` under **Files**.
2. As batch script:

   ```bat
   @echo off
   msiexec /i Notiflag.msi SERVERURL=https://status.example.com CLIENTTOKEN=<CLIENT_TOKEN> /qn /norestart
   exit /b %ERRORLEVEL%
   ```

**Atera, N-able, Tactical RMM and others:** run the MSI or `install.cmd` as system with the
[values for every tool](#values-for-every-tool).

## Action1

Following [Customize software package installation](https://www.action1.com/documentation/customize-package-installation/) (we
could only read excerpts): create a custom package with `Notiflag.msi` and enter in the version, under **Installation**, as
**Silent install switches**:

```text
/qn /norestart SERVERURL=https://status.example.com CLIENTTOKEN=<CLIENT_TOKEN>
```

## ACMP (Aagon)

Following [Create a Windows package (German)](https://doc.aagon.com/bin/view/ACMP/67/ACMP-Solutions/Client%20Commands/Client%20Command%20erstellen/Paket%20Wizard/Windows%20Paket%20erstellen/):

1. In the package wizard, choose the installation type for MSI/MSP files and add `Notiflag.msi`.
2. On the last page, set `SERVERURL` and `CLIENTTOKEN` in the MSI properties.

According to the guide the wizard only takes transform files in CSV format, so `Notiflag.mst` does not fit there. We could not
check whether it accepts new properties. If not, run `install.cmd` through a Client Command.

## opsi

Following [Integrating your own software (German)](https://docs.opsi.org/opsi-docs-de/4.3/clients/windows-client/softwareintegration.html):
create an opsi product, put `Notiflag.msi` next to the script and add to the section `[Winbatch_install]` of
`setup.opsiscript`:

```text
msiexec /i "%ScriptPath%\Notiflag.msi" SERVERURL=https://status.example.com CLIENTTOKEN=<CLIENT_TOKEN> /qn /norestart
```

Then build it with `opsi-makepackage` and install it on the server with `opsi-package-manager -i`.

## Other tools

We have no separate guide for HCL BigFix, Tanium, Omnissa Workspace ONE and Matrix42 Empirum. If they
can run an MSI or a script as system, the [values for every tool](#values-for-every-tool) are enough.
