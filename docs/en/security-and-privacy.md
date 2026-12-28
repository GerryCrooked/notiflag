---
id: security
title: Security and privacy
description: Security model, stored data, data flows and deliberate limits of Notiflag – worth reading carefully before rolling it out in your company.
lang: en
slug: security-and-privacy
order: 14
---

# Security and privacy

Read this before rolling out. Notiflag is deliberately small: a server you run yourself, without cloud and without
telemetry.

## Security model

| Topic | How |
|---|---|
| **Transport** | The server speaks HTTP behind a TLS reverse proxy and by default listens on `127.0.0.1` only. The client refuses servers without HTTPS (except `localhost`). |
| **Web UI sign-in** | With `ADMIN_TOKEN` or a directory account from `AD_ADMIN_GROUP`. Session cookie `Secure`, `HttpOnly`, `SameSite=Strict`, valid for `ADMIN_SESSION_HOURS`. Because of `Secure`, a sign-in only lasts over HTTPS (exception in most browsers: `http://127.0.0.1` and `http://localhost`). Failed sign-ins are delayed; there is no account lockout. |
| **Tokens** | `ADMIN_TOKEN` (everything) and `CLIENT_TOKEN` (read messages, raise the silent alarm) live in `.env`: random, at least 32 characters, different. Tokens of sources are shown once, stored as SHA-256 hashes only, never exported, and can be replaced (from 0.14 on); the token of a source can only open and resolve its own messages. |
| **Shared client token** | All desktops use the same `CLIENT_TOKEN`, readable by local users. The client states its own user and computer name. Recipients therefore control **who is shown** a message, not who **could** read it. No confidential content in messages. |
| **Directory** | LDAP with StartTLS or LDAPS and certificate verification, read-only account. Nested groups count for recipients, not for admin sign-in. |
| **Entra ID** | Your own app registration in your tenant, read-only permissions, sign-in with a certificate instead of a password; the private key stays on the server. The server does not take the client's word for who sits at a PC but checks a token signed by Microsoft. See [Entra ID](entra-id.md). |
| **Container** | Read-only file system, no capabilities, `no-new-privileges`; only `/data` is writable. |
| **Desktop client** | Runs per user session without admin rights. It only creates and positions its own windows (the one exception: the explicitly experimental Remote Desktop option). Sign executable and MSI before distribution. |
| **Sounds** | Only admins upload WAV files (up to 1 MB, checked for a RIFF/WAVE header). Values other than the offered Windows sound names are dropped. |
| **Offline** | If the server is unreachable, clients keep the last state and never report "resolved" on their own. |

**Recommendations:** restrict the web UI to the admin network through your network or reverse proxy; expose at most
`/api/hooks/` to the outside; `.env` with permissions `600` (`scripts/setup.sh` does this); rotate tokens when in doubt.

## Not an alerting system

Delivery is best effort; there is no acknowledgement. Do not use Notiflag as the only channel for safety-critical
alerts – this applies to the [silent alarm](silent-alarm.md) in particular.

## What data is stored

Everything is in one SQLite file on your server:

| Data | Content | Retention |
|---|---|---|
| Messages | Title, text, severity, recipients, times, who created/approved/changed/resolved (user name, `api`, source, service provider, `alarm:<user>@<computer>`) | resolved: `RETENTION_DAYS` (default 90) days |
| Computers | Computer name, last signed-in user, client version, last contact, time of the last goodbye (from 0.13, for the overview "Computers that stopped reporting"); from 0.14 also the reason for it (signed out, shut down, asleep; only until the next contact), time of the first contact and whether it is a terminal server | shown and counted for 30 days; one record per computer is kept (currently without automatic deletion) |
| Sessions | Computer name, user, last contact, with Entra ID also the object ID of the verified account; needed for the silent alarm on terminal servers | about 10 minutes after the last contact |
| Where a message arrived (from 0.14 on) | per message a check value (hash) of message ID, computer and user, only for counting. It looks different in every message, and there are no lists of who saw what. Somebody with the database and the names could work it out. Silent alarms are left out | only while the message is on screen; after that only the number stays |
| Settings | Branding, bar, sounds, silent alarm, notification groups, favourites, message templates, sources (token as hash), rules, names of deleted sources while rules name them | until changed |
| Backups on the server | everything of this table that is in the database, as a copy in `/data/backups` | automatic ones: the newest 7 (adjustable, `0` = none); before a restore: the newest 5; saved by hand: until deleted |
| Directory | User names, groups, OUs from AD | in memory only, re-read regularly |
| Entra recipients (only with `ENTRA_ENABLED=yes`) | Name and object ID of the groups and users used as recipients (for users also the sign-in name), plus the object IDs of group members without names | while in use, then 24 hours |
| Entra account at the computer (only with `ENTRA_ENABLED=yes`) | Object ID of the last verified account per computer; the token itself is never stored | like *Computers* |

**On the computers** the client only keeps, in the user's profile (`%LOCALAPPDATA%\Notiflag`): own sounds, the log
and – when [Server not reachable](appearance.md#server-not-reachable) is on – `offline.json` with the settings of that
message including the targets (host names, addresses), the look of the bar and a yes or no whether this
user at this computer is an admin recipient. With *Show nothing when away* (from 0.13.1, on by default) it also holds
up to 20 networks through which the computer reached the server (gateway addresses, DNS suffix or VPN adapter) and
whether a cable was plugged in last. This never leaves the computer. No messages, no lists of users or groups, no identifiers of other people.
When the setting is off, the client deletes the file.

**Personal data** are mainly user names (last user per computer, admins in the history, who raised a silent alarm)
and computer names that point to a person. The usual legal basis is the legitimate interest in running IT; for the
silent alarm, inform the users and, where applicable, involve the works council and data protection officer.

**For your record of processing activities and data processing agreement:** Entra ID adds the object IDs of group members
and of the signed-in account. If a service provider runs the server for you, list them among the types of data in your
agreement. The data is fetched between your server and your own Microsoft tenant; the vendor of Notiflag receives none
of it.

With a [hub](service-provider-hub.md#what-is-sent-to-the-hub), the data sent to the provider belongs in that list too. Entra
users, Entra groups and members of groups do not go to the hub, names of notification groups only if you share them.

## What data leaves the server

| To | Only if | What |
|---|---|---|
| License portal | `LICENSE_KEY` set | Key, random installation id, version, name, number of computers – see [License](license.md#what-is-sent-to-the-license-portal) |
| Service provider's hub | `HUB_URL` set | Version and name of the server; computer names with client version and last contact; title and severity of all active messages; names of the shared notification groups; state of the hub's messages with the name of the admin who acted; for silent alarms usually user and computer name and who takes care of it; with Entra ID when the last sync was and whether it is out of date – see [For IT service providers](service-provider-hub.md#what-is-sent-to-the-hub) |
| Microsoft Graph | `M365_*` set | Reads your tenant's service health issues; nothing is sent to Microsoft apart from the sign-in |
| Microsoft Entra ID and Graph | `ENTRA_ENABLED=yes` | Sign-in with a certificate; search for groups and users with the text you type, reading the members of groups in use. Messages are not transferred |
| Domain controller | `AD_ENABLED=yes` | Read-only LDAP queries |
| GitHub (`api.github.com`) | `UPDATE_CHECK` not `no` (on by default) | Every 6 hours a request for the newest release, for the update notice. Nothing about your installation is sent; GitHub sees the server's address |

Nothing else: no telemetry, no usage statistics, no external fonts or scripts in the web UI.

## Logs

- **Server log** (`docker compose logs`): starts, monitoring events (source, key, outcome), directory sync,
  silent alarms with user, computer, computer in front of the Remote Desktop session (from 0.14 on) and sender address. Rotation through Docker's log settings.
- **Client log** `%LOCALAPPDATA%\Notiflag\client.log`: start, connection, display decisions, names of targets with
  reachable/not reachable, the cause found while the server is away. Never the token, never the title or text of a
  message.

There is no separate audit log of settings changes yet.

## Backups

The SQLite file in the volume contains all data – see [Backup and restore](server-installation.md#backup-and-restore).
Treat backups and `.env` like the tokens themselves.

- What the web interface gives out for download is always encrypted with a password (AES-256-GCM,
  PBKDF2-HMAC-SHA256 with 600,000 rounds, at least 10 characters). There is no unencrypted download.
- The daily backups in `/data/backups` are not encrypted, like the database in the same volume. Whoever can read the
  volume can read both.
- Downloaded backups contain personal data; keeping and deleting them is up to you. Messages deleted after their
  retention period remain in older backups.
- Tokens, passwords and keys from `.env` are in no backup.

## Reporting security issues

Please not as a public issue, but confidentially to the contact address on [notiflag.de](https://notiflag.de/en/).
