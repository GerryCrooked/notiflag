---
id: baramundi
title: baramundi
seo_title: Notiflag and baramundi: deploy the client, connect messages
description: Deploy the Notiflag client with the baramundi Management Suite – and what baramundi can send to Notiflag as a message.
lang: en
slug: baramundi
order: 18
---

# baramundi

**In short:** deploying the Notiflag client with the baramundi Management Suite (bMS) is the obvious use. Sending messages
from baramundi to Notiflag only works with a script that queries baramundi regularly. We found no outgoing webhook in the
public material.

> **Untested, based on vendor documentation only.** We had no baramundi system. Commands and paths of the Notiflag client
> come from our installer, statements about baramundi from the [sources](#sources) below. Menu names may differ between
> versions. As of December 8, 2026.

## Deploy the Notiflag client with the bMS

### 1. Get the package

In Notiflag: **Computers → Download the package for this server**. The ZIP contains `Notiflag.msi`, `install.cmd`,
`uninstall.cmd` and `README.txt`. Your server's address and client token are already in `install.cmd`, so keep the package
on an internal share.

Unpack it into one folder per version on the share the bMS installs from, for example `Notiflag\0.7.1\`.

### 2. Create the application

Create a Windows application in the bMS:

| Setting | Value |
|---|---|
| Name, vendor, version | `Notiflag`, `Notiflag`, version of the MSI |
| Architecture | 64-bit |
| Install | `install.cmd` from the version folder |
| or directly | `msiexec /i Notiflag.msi SERVERURL=https://status.example.com CLIENTTOKEN=<CLIENT_TOKEN> /qn /norestart` |
| Uninstall | `uninstall.cmd` from **the same** version folder |
| Context | computer, with administrator rights (local system); no user needs to be signed in |
| Success | exit code `0`; `3010` means successful, restart required |

### 3. Detection

Detect the client by one of these:

- **File:** `C:\Program Files\Notiflag\notiflag-client.exe` exists.
- **Installed software:** name `Notiflag` with the expected version. Use this rule if the bMS should also recognise
  updates.

Do **not** use the MSI's ProductCode: it changes with every build. The file version of the EXE does not work either,
because the EXE contains no version information.

### 4. Create and test the job

1. Create a job with a step that installs the application.
2. Assign it to one test PC first. After the installation the client starts in every signed-in session.
3. In Notiflag, check under **Computers** that the PC appears, and send it a test message.
4. Then assign the job to the group you want.

### 5. Update and remove

- **Update:** put the new package into a new version folder, create the application in the new version, assign the job. The
  MSI replaces older versions itself and keeps address and token. There is no need to uninstall first.
- **Change server or token:** run the installation again with the new values. Make sure a detection rule does not skip
  the job.
- **Remove:** `uninstall.cmd` needs the MSI that was used for the installation. With a different version `msiexec` returns
  error `1605` (product not installed).

### Proactive Hub

According to baramundi, the Proactive Hub can install and uninstall packages from a verified catalogue, for single endpoints
or the whole environment. We could not confirm that you can upload **your own MSI** with parameters there. Ask baramundi
first; until then the bMS, Intune or a [group policy](windows-client.md#group-policy) is the safe way.

## Messages from baramundi to Notiflag

### What baramundi offers

| Question | Answer |
|---|---|
| Does the Proactive Hub send alerts by webhook, e-mail or Teams? | We found no evidence for webhooks or Teams. A product page about its predecessor perform2work mentions e-mails to ITSM systems, but neither a format nor an all-clear. |
| What can the Proactive Connect API do? | GraphQL API with OAuth 2.0 (client credentials). The guide shows queries for companies, environments and endpoints, including `insights` with anomaly score, status and last detection. It does not mention alerts. At most 10 results per page for endpoints; it says nothing about rate limits. The full schema needs credentials. |
| What does the bMS report itself? | Personal notifications by e-mail, for example about jobs (mentioned in the 2026 R2 release notes). The bConnect schemas published by baramundi (2025 R2 to 2026 R2) contain no webhook. |
| What can be queried through bConnect? | Job instances with state (`FinishedSuccessfully`, `FinishedWithError` …), endpoint and time of the last action; last contact of a Windows endpoint (`lastSeen`); from 2026 R1 on rule violations and vulnerabilities. |

### Which way fits

| Way | Assessment |
|---|---|
| a) Webhook of the Proactive Hub | Not possible as long as baramundi does not document one. |
| **b) Script that polls bConnect** | **Recommended if you need messages.** Only for selected jobs that affect users. Problem on `FinishedWithError`, all-clear on `FinishedSuccessfully` of the same job instance. Key `baramundi-<job instance ID>`. |
| c) n8n workflow | Possible with baramundi's n8n node. The vendor calls it a *technical preview* and advises against production use. |
| d) PowerShell step in the job | A makeshift: the step must still run after an error, and you have to send the all-clear yourself. |

Notiflag does not ship a ready-made script at the moment. If you write your own, send the
[generic format](monitoring.md#generic-format):

```json
{
  "status": "problem",
  "key": "baramundi-<job instance ID>",
  "host": "SRV-ERP01",
  "service": "ERP update",
  "message": "The job has failed."
}
```

The all-clear carries the same `key` and `"status": "ok"`.

**Consider first whether users should see this.** A failed job on a single PC matters to IT, not to the whole company. For
outages of servers and services, [monitoring](monitoring.md) is the better source. If you use PRTG, baramundi offers sensors
for the bMS; their alerts reach Notiflag through the PRTG integration.

## Sources

- [Proactive Connect API: guide and examples](https://github.com/baramundisoftware/Proactive-Connect)
- [PowerShell module bConnect](https://github.com/baramundisoftware/PS-bConnect)
- [bConnect-Mock with the API schemas 2025 R2 to 2026 R2](https://github.com/baramundisoftware/bConnect-Mock)
- [n8n node for bConnect](https://github.com/baramundisoftware/n8n-bConnect-connector)
- [PRTG sensors for the bMS](https://github.com/baramundisoftware/PRTG-Sensors)
- [Release notes bMS 2026 R2 (PDF)](https://cms.baramundi.com/fileadmin/Produkt/01_Management_Suite/Release_Notes/ReleaseNotes_2026R2.pdf)
- [What's new in the Proactive Hub](https://www.baramundi.com/en/products/baramundi-proactive-hub-updates)
- [perform2work (product page)](https://www.baramundi.com/en-us/products/baramundi-proactive-hub/perform2work)

We could read the product pages and the release notes only as excerpts through a search engine, and the
[baramundi documentation](https://docs.baramundi.com/) not at all. "Not found" therefore does not mean "does not exist".
