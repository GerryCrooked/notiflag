---
id: client
title: Windows client
seo_title: Install and deploy the Windows client – Notiflag Docs
description: Roll out the Notiflag client with the MSI, Group Policy, Intune or a script, and how it behaves with full-screen windows and on terminal servers.
lang: en
slug: windows-client
order: 5
---

# Windows client

The client is a single small program (`notiflag-client.exe`) that runs in each user session. No service, no admin
rights, no runtime. It runs on Windows 10 and 11 and on terminal servers (Remote Desktop Session Host).

## Roll out with the MSI (recommended)

The MSI is one generic package for every computer. Server address and client token are passed as parameters and
remembered for later updates:

```bat
msiexec /i Notiflag.msi SERVERURL=https://status.example.com CLIENTTOKEN=<CLIENT_TOKEN> /qn
msiexec /x Notiflag.msi /qn
```

The MSI

- installs per machine to `C:\Program Files\Notiflag`,
- adds the autostart entry for all users (`HKLM\…\Run`),
- stores address and token under `HKLM\Software\Notiflag`,
- ends a running client before replacing it and upgrades older versions in place,
- then starts the client again in every signed-in session (a one-off scheduled task for the group Users that is
  deleted right away; turn it off with `NOSTART=1`).

Otherwise the client starts at each user's next sign-in. Running it again with a different `SERVERURL` or `CLIENTTOKEN`
switches the computer over; a running client picks the new values up within half a minute. Without parameters the
stored values stay.

### Where do I get the MSI?

Under **Computers → Install** in the web UI you choose how to roll it out: software deployment, Group Policy or a single
computer. Then you find there:

- **Download the package for this server**: a ZIP with the unchanged `Notiflag.msi` plus `install.cmd` and
  `uninstall.cmd`, filled in with this server's address and client token.
- **Only the installer (Notiflag.msi)**: the MSI on its own.
- **Transform (Notiflag.mst)**, with *Group Policy*: this server's address and client token as a ready-made MST. It is also in the ZIP. Available from version 0.8.0.
- The ready commands. The client token is hidden in them; **Copy** takes it along.

The released server image contains the MSI. For a self-built server see [Build the client](#build-the-client).

### Group Policy

Group Policy software installation cannot pass parameters to an MSI. Use the ready-made MST:

1. Put `Notiflag.msi` and `Notiflag.mst` from the package on a share the computer accounts can read.
2. In the Group Policy: *Computer Configuration → Policies → Software Settings → Software installation → New → Package*.
   Select the MSI through its network path (`\\server\share\…`) and choose **Advanced** as method.
3. On the **Modifications** tab, add `Notiflag.mst` and **only then** confirm with OK. An MST cannot be added later.
4. The computer installs at its next start.

The same MST fits every version of the MSI. You only need a new one if the address or client token changes. It contains the
client token, so keep it on internal shares.

**Alternative startup script** (*Computer Configuration → Policies → Windows Settings → Scripts → Startup*): add
`install.cmd` with the MSI in the same folder. The computer installs or updates at start; running it again does no harm.

### Install first, set the values later

Without address and token the MSI stops, so that a forgotten parameter is noticed. With `UNCONFIGURED=1` it installs anyway
(from version 0.8.0):

```bat
msiexec /i Notiflag.msi UNCONFIGURED=1 /qn
```

The client then shows nothing and waits. As soon as the strings `ServerUrl` and `ClientToken` exist under
`HKLM\Software\Notiflag`, for example from Group Policy (*Preferences → Windows Settings → Registry*), it connects within
half a minute.

### Intune, SCCM, Ivanti, Chocolatey and others

Step by step: [Software deployment](software-deployment.md), including detection, exit codes and updates.

**In Intune**, deploy it as a Win32 app, not as a line-of-business app: Microsoft allows only one command-line argument
there, and Notiflag needs address and token.

## Roll out with the script

For a quick test with the plain executable:

```powershell
.\scripts\install-client.ps1 -ExePath .\notiflag-client.exe -ServerUrl https://status.example.com -Token '<CLIENT_TOKEN>'
```

The script copies the executable to `%ProgramFiles%\Notiflag`, writes `%ProgramData%\Notiflag\client.json` and adds
the autostart entry. It can run as SYSTEM from a deployment tool. `scripts\uninstall-client.ps1` removes everything.

`client.json`:

```json
{ "server_url": "https://status.example.com", "client_token": "<CLIENT_TOKEN>" }
```

Order of configuration: values from the MSI (registry) → `%ProgramData%\Notiflag\client.json` → `client.json` next to
the executable (handy for testing).

## What users see

- **The bar** sits at the top or bottom of the screen as a real desktop toolbar (AppBar): maximised windows move out
  of the way instead of being covered. New messages first appear taller, then shrink to the normal height.
- **Content**: `Label: Title – Message` in white, for example "Outage: E-mail is disrupted – We are working on it."
- **Colours**: red = outage, orange = degraded, blue = notice, green = resolved, violet = silent alarm.
- **Several messages** take turns every 7 seconds, outages first. An active silent alarm keeps the left part (40 %)
  while the others rotate on the right.
- **Resolved**: the message turns green and disappears after the configured time (default 90 seconds).
- **Sounds**, when switched on: once per new message, for the most urgent one.
- Users cannot dismiss the bar – it disappears when the message is resolved. Exception from 0.13.1: the client's own
  message for an [unreachable server](appearance.md#laptops-and-on-the-road) has "× Hide" at the right end.

Multiple monitors, different DPI, monitors added or removed, resolution changes and Explorer restarts are handled.

## Full-screen windows and Remote Desktop

**Full-screen windows** (presentations, videos, Remote Desktop in full screen): with *Stay visible above full-screen
windows* (default: on) the bar overlays the top or bottom strip of that window. The other window is never moved or
resized. What the bar covers then: at the top, title bars of maximised windows and the connection bar of a remote
session; at the bottom, its taskbar. Switched off, full-screen windows cover the bar.

**When a Remote Desktop session fills a monitor** (classic client `mstsc.exe`):

| Setting | Behaviour |
|---|---|
| *Hide the bar on that monitor* (default) | The local bar steps aside on that monitor. The client on the session host shows the message inside the session. **Requires** the client on the session hosts too – without it, users in a full-screen session see nothing |
| *Show the bar on top of it* | The bar overlays the session like other full-screen windows |
| *Experimental: take the session out of full screen* | While a message is shown, a single-monitor session leaves full screen and is fitted next to the bar; once the bar is gone it returns to full screen. Multi-monitor sessions are not touched |

An active silent alarm is always visible, also over full screen and in mode *Hide*.

**Terminal servers**: install the MSI on the session hosts too. The client then runs in every session, reserves space
there like on a local desktop and shows the messages of the signed-in user.

## Connection and outages

- The client holds a long-poll connection to the server; new messages appear in about a second.
- If the server is unreachable, it keeps showing the last known state and retries with growing intervals. It never
  reports "resolved" on its own.
- With [Server not reachable](appearance.md#server-not-reachable) it shows a message of your own after a time you
  choose – without a sound, and also after a restart while the server is away (`offline.json`).
- The client only talks HTTPS (except to `localhost`). The certificate must be valid for Windows.
- From 0.13 on it says goodbye to the server when the user signs out, Windows shuts down or goes to sleep (2 seconds
  at most, without holding up the sign-out). It then does not ask again until the computer wakes up. From 0.14 on it says why:
  signed out, shut down or asleep.

### What every computer is doing

**Computers → Overview** shows all computers of the last 30 days in one list, with last user, status and client version. A
click on a column sorts it; the buttons above filter and give the numbers:

| Status | Meaning |
|---|---|
| **Connected** | last contact at most 90 seconds ago |
| **Not reporting** | [quiet unexpectedly](#computers-that-stopped-reporting) |
| **Signed off** | the user signed out; clients before 0.14 give no reason and are always listed here |
| **Switched off** | shut down properly (from client 0.14 on); also during a restart, which Windows does not tell apart |
| **Asleep** | gone to sleep, reports again once it wakes up (from client 0.14 on) |
| **Last seen …** | everything else, for example switched off for longer |

A client is **outdated** when it is older than the installer on the server. A click on a computer shows its details, its
groups and what it shows right now; from there, **Send a message by hand** writes to it.

**Limit:** if somebody signs out and switches the computer off only after that, it stays **Signed off**, because no client
runs any more after the sign-out. The next contact resets the status in any case.

**Group by → By group** (for every status from 0.14 on) sorts the list by the AD groups, OUs, Entra ID groups and
notification groups that are used as recipients somewhere. The users signed in right now count, otherwise the last one.
The server only uses what it knows for recipients anyway; a computer can appear in several groups.

### Terminal servers

From 0.14 on the client finds out by itself that it runs on a terminal server; there is nothing to set at installation.
Terminal servers are Windows Servers with the role *Remote Desktop Session Host* and Windows Enterprise multi-session
(Azure Virtual Desktop). A server that only admins sign in to by Remote Desktop is not one.

- In the overview it is **one line** with a mark and the number of users connected; the button **Terminal servers** shows
  only these. The search finds it by each of its users as well.
- A click shows the groups **per user** and what each one sees right now. Groups apply to each user, not to the server.
- It counts as signed off once the last session has said goodbye; the reason of that one counts.
- For the [license](license.md#how-pcs-are-counted) it is one computer.

### Computers that stopped reporting

**Computers → Overview → Not reporting** lists the computers that are quiet unexpectedly; the **Messages** page then shows
a quiet line at the top such as "12 computers have not reported since 10:31 · Show list". No red and no sound – often
it is simply the end of the working day.

A computer counts when it

- contacted the server in the **last 24 hours** – computers switched off for longer (weekend, holidays) do not count,
- has been quiet for **more than 5 minutes** (adjustable above the list, 2–60 minutes). A running client contacts the
  server about every 25 seconds, so 5 minutes are more than ten missed rounds,
- and did **not say goodbye** (sign-out, shutdown, sleep, from client 0.13 on). Older clients do not say goodbye; a
  switched-off computer with an older client therefore stays in the list for up to 24 hours. On a terminal server,
  signing out ends only the user's own session: the server counts as signed off once the last session has said goodbye.

After a restart of the server, quiet time only counts from the start, so an update does not raise a false alarm. The
time "since 10:31" is only shown when the computers went quiet within a quarter of an hour, otherwise only the number.

**By group** tells you whether only one department is affected.

## Log

`%LOCALAPPDATA%\Notiflag\client.log` in the user's profile: start, configuration errors, connection changes,
decisions about full screen and Remote Desktop, the silent alarm key combination, when the message for an
unreachable server appears and disappears with the cause found (without title and text), the results of the targets
and the goodbye at sign-out or sleep. Never the
token.

## Uninstall

```bat
msiexec /x Notiflag.msi /qn
```

Or `uninstall.cmd` from the package, or *Settings → Apps* in Windows. Installed with the script:
`scripts\uninstall-client.ps1`.

## Build the client

Only needed if you build the server yourself or ship the client under your own name.

- **GitHub Actions**: every push builds `notiflag-client.exe` and `Notiflag.msi` (artifact
  `notiflag-client-windows-x64`).
- **Linux, in a container**: `scripts/build-client.sh` → `dist/notiflag-client.exe`.
- **Windows**: `cd client && cargo build --release --locked`.

Official releases from 0.10.1 on are signed (executable and MSI, "Gerhard Klein", with timestamp); the server hands out
these files too. Executables and MSIs you build yourself are unsigned. Sign them with your code-signing certificate before
distribution:

```bat
signtool sign /fd SHA256 /tr <RFC 3161 timestamp URL> /td SHA256 /sha1 <thumbprint> notiflag-client.exe
```

The server deliberately does not sign: a signing key on a web-reachable machine would be the most valuable thing to
steal in the whole set-up.

Your own name (folders, window class): build the client with `NOTIFLAG_APP_NAME=Acme`, the MSI with
`-d Name=Acme -d Manufacturer="Acme Ltd"`, the script with `-Name Acme`. Everything on the bar comes from the server
anyway.
