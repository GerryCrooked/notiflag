---
id: entra-id
title: Entra ID / Microsoft 365
seo_title: Connect Notiflag to Entra ID – Docs
description: Create the app registration for Entra ID, which permissions Notiflag gets and why, and test the Windows clients' sign-in without a prompt.
lang: en
slug: entra-id
order: 19
---

# Entra ID / Microsoft 365

For customers without on-premises AD (cloud-only) and for hybrid environments: messages go to Entra groups and single
Entra users, just as with [Active Directory](active-directory.md) to AD groups. From version 0.9.0, server and client.

Notiflag needs an **app registration in the customer's tenant** for this. Every customer has their own; there is no
shared app of the vendor. The server's private key stays on the server.

## Which permissions and why

| Permission | Type | What for |
|---|---|---|
| `GroupMember.Read.All` | application, read-only | Read the members of the groups used as recipients (nested ones too) |
| `User.Read.All` | application, read-only | Search users as recipients, show the names of users and group members |
| `notiflag.client` | delegated, own API | The Windows client proves to the server who is signed in |
| `openid`, `profile`, `offline_access`, `User.Read` | delegated, Microsoft Graph | Sign-in without a prompt: Windows asks for these basics with every token. The client reads no data with them. |

None of them can write.

Apps created with a version of the script before December 2026 also have `Device.Read.All` (application). Notiflag
no longer needs it. The script never removes anything; by hand: Entra admin center → *App registrations* → Notiflag →
*API permissions* → *…* next to `Device.Read.All` → *Remove permission*, and confirm revoking the admin consent for it
if asked. The script grants admin consent for all of them, for all users of the tenant; otherwise every
user would get a prompt. With `-ServiceHealth`, `ServiceHealth.Read.All` is added and the
[Microsoft 365 service health check](monitoring.md) uses this app too.

## Create the app

As **Global Administrator** or **Privileged Role Administrator**, in a normal PowerShell window (no elevated shell
needed):

```powershell
# once: both modules are needed
Install-Module Microsoft.Graph.Applications, Microsoft.Graph.Identity.SignIns -Scope CurrentUser

Unblock-File .\New-NotiflagEntraApp.ps1
.\New-NotiflagEntraApp.ps1 -TenantId <tenant ID> -CertificatePath .\entra-cert.cer
```

- The script is in the repository at `scripts/New-NotiflagEntraApp.ps1` and attached to every
  [release](https://github.com/GerryCrooked/notiflag/releases/latest), as is `setup-entra.sh`.
- `-CertificatePath` is the **public** certificate that `scripts/setup-entra.sh` creates on the server. Without it,
  upload it later in the portal under *Certificates & secrets*.
- At the end the script prints the values for `.env` and a test command.
- Under the execution policy `RemoteSigned`, `Unblock-File` is enough. `Set-ExecutionPolicy -Scope Process Bypass`
  does not help where a group policy sets the policy.

### Complete an existing app

If a run stops halfway, or a newer version of the script sets up more, the same call with `-ClientId` completes the
existing app:

```powershell
.\New-NotiflagEntraApp.ps1 -TenantId <tenant ID> -ClientId <application ID>
```

Every step checks first and only adds what is missing; nothing is removed. The script never creates a second app with
the same name.

## Set up the server

On the Notiflag server, in the folder with `compose.yaml`, as root:

```sh
sh scripts/setup-entra.sh      # in the repository; next to compose.yaml: sh setup-entra.sh
```

The script creates `entra/entra.pem` (private key and certificate, readable for the container only) and
`entra/entra.cer` (public certificate) and mounts the PEM file read-only at `/run/secrets/entra.pem`. `entra.cer`
goes to the Windows PC for `-CertificatePath`. Then in `.env`:

```sh
ENTRA_ENABLED=yes
ENTRA_TENANT_ID=<tenant ID>
ENTRA_CLIENT_ID=<application ID>
# optional: ENTRA_SYNC_MINUTES=15 (5–1440), ENTRA_CERT_PATH=/run/secrets/entra.pem
```

If a `compose.override.yaml` exists already, the script leaves it alone and writes the mount into its own
`compose.entra.yaml`. Then name all files when starting (`docker compose -f compose.yaml -f compose.override.yaml -f
compose.entra.yaml up -d`) or copy the line into the existing file. If the override file sets its own image, that image
runs instead of the one you want. Check before starting, with the same `-f` options:

```sh
docker compose config | grep -E 'entra.pem|image:'
```

The output must show the mount **and** the image you want (0.9.0 or later).

If the file is missing in the container, the server stops at start with a message about `ENTRA_CERT_PATH`.

There is no client secret for Entra, only the certificate.

After `docker compose up -d`, use **Settings → Connections → Entra ID → Test connection** in the web UI. An error is shown with
Microsoft's complete text including the `AADSTS` code. The most common ones:

| Message | Cause |
|---|---|
| `AADSTS700027` | `entra.cer` is not uploaded to the app yet, or it is another one |
| `AADSTS700016` | `ENTRA_CLIENT_ID` does not belong to this tenant |
| `Insufficient privileges` | The admin consent is missing |

## Prepare the clients

- Client 0.9.0 or later on PCs joined to Entra (*Entra-joined*; *hybrid joined* should work the same way but is not tested yet).
- `SERVERURL` must start with **`https://`** and Windows must trust the certificate, for example
  `msiexec /i Notiflag.msi SERVERURL=https://status.example.com CLIENTTOKEN=… /qn`. The only exceptions are
  `http://127.0.0.1` and `http://localhost`. The server itself speaks HTTP and belongs behind a
  [reverse proxy](server-installation.md#https-reverse-proxy).
- The **Computers** page shows *Entra ID verified*, *no Entra ID sign-in* or *client too old* per PC.

## Choose recipients

Wherever recipients are set – message, rule, source, notification group, silent alarm – there are the kinds **Entra
group** and **Entra user**: type at least two characters of the name and tick the results.

- The server reads the members of groups in use right away and then every `ENTRA_SYNC_MINUTES`, through nested groups as
  well. It does not read other groups.
- Entra groups can also decide, by **who raises a silent alarm**, who receives it, see
  [rules](silent-alarm.md#rules-other-recipients-depending-on-who-raises-it).
- If Microsoft cannot be reached, the last known members stay valid; the settings then say *Out of date*.
- Somebody does not get a message: **Settings → Connections → Entra ID → Members** shows whom a group reaches and on which
  computer the account was last verified.

## How the client proves who is signed in

Through the Web Account Manager of Windows, the client gets a token for the signed-in account **without a prompt**:
scope `api://<application ID>/notiflag.client`, in the computer's tenant (from its Entra join), in v2.0 mode. The token
stays in memory and goes to the server in the header `X-Notiflag-Identity`. The server checks signature, issuer,
tenant, audience, issuing app and scope; only then do `entra-*` recipients match. A computer without a valid token
still gets every other message.

The client needs nothing extra for this, not even the Visual C++ runtime.

## No device groups

Entra device groups (Intune groups, for example) are **not** possible as recipients. The server would need a device ID
signed by Microsoft. The token Windows issues to the client holds none (`deviceid` is a restricted claim at Microsoft
and cannot be requested as an optional claim; tested with Windows 11, Entra-joined, December 2026). The server
deliberately does not accept a device ID the client merely reports: otherwise any computer could put itself into any
device group.

Instead:

- **User groups**: the people working on the devices are usually in a group already ("Sales" rather than "Sales
  laptops"). Dynamic user groups follow departments or sites automatically.
- **Computers by name**: `host:NB-SALES-*`, if device names follow a pattern (Autopilot naming template).

## Test the clients' sign-in

On a PC joined to Entra (`dsregcmd /status`: `AzureAdJoined : YES` and `AzureAdPrt : YES`), as a normal user:

```
notiflag-client.exe --entra-test <application ID>
```

The client shows a report and writes it to `%LOCALAPPDATA%\Notiflag\entra-test.txt`. It holds IDs only, no token.
The first line says whether the server would accept the token (`Result: YES`).
Devices that are only registered (*WorkplaceJoined*) have no Primary Refresh Token; sign-in without a prompt does not
work there.
