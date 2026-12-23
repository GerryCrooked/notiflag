---
id: configuration
title: Configuration
seo_title: Configure the Notiflag server: all settings – Docs
description: Every setting of the Notiflag server at a glance: variables in the .env file, options in the web UI, default values and examples.
lang: en
slug: configuration
order: 4
---

# Configuration

Notiflag has two places for settings:

- **`.env`** next to `compose.yaml`: secrets, network, directory, Entra ID, license, hub, Microsoft 365. Changes apply after
  `docker compose up -d`.
- **Web UI → Settings**: everything users see and hear. Changes apply to all clients immediately. Integrations, rules
  and groups have their own pages: **Monitoring**, **Rules** and **Computers → Groups**.

## Settings in `.env`

### Basics

| Variable | Default | Meaning |
|---|---|---|
| `ADMIN_TOKEN` | – (required) | Sign-in to the web UI and admin API. Random, at least 32 characters: `openssl rand -hex 32` |
| `CLIENT_TOKEN` | – (required) | The clients read their messages with it. Random, at least 32 characters, different from `ADMIN_TOKEN` |
| `HTTP_PORT` | `8080` | Port of the container on the host |
| `BIND_ADDRESS` | `127.0.0.1` | Address on the host. `127.0.0.1` = only for a reverse proxy on the same host |
| `RETENTION_DAYS` | `90` | How long resolved messages stay in the history |
| `RUST_LOG` | `info` | Log detail (`warn`, `info`, `debug`) |
| `DATABASE_PATH` | `/data/notiflag.sqlite` | Database file in the container |
| `LOCALES_DIR` | `/data/locales` | Folder for uploaded or own language files (see [Appearance and sounds](appearance.md#language)) |
| `BACKUP_DIR` | `backups` next to the database, so `/data/backups` | Folder of the backups on the server (see [Backup and restore](server-installation.md#backup-and-restore)) |
| `BACKUP_MAX_MB` | `512` | Largest backup that can be uploaded and restored (1 to 4000) |
| `CLIENT_MSI` | `/data/Notiflag.msi`, else the one in the image | Installer offered under **Computers → Install** |
| `ADMIN_SESSION_HOURS` | `8` | How long a web UI sign-in lasts |
| `UPDATE_CHECK` | `yes` | `no` = do not ask GitHub for new releases; the web UI then shows no update notice. See [Updating](server-installation.md#updating) |
| `UPDATE_CHECK_HOURS` | `6` | Interval of that check (1 to 168) |
| `NOTIFLAG_VERSION`, `NOTIFLAG_IMAGE` | `0.13`, `docker.io/notiflag/server` | Read by Docker Compose, not by the server: version and image. See [Image and version](server-installation.md#image-and-version) |

Changing `CLIENT_TOKEN` disconnects every client until it has the new token (redeploy the MSI with
`CLIENTTOKEN=<new>`).

### Active Directory

| Variable | Default | Meaning |
|---|---|---|
| `AD_ENABLED` | `no` | `yes` = sign in with a directory account, recipients by group, OU and user |
| `AD_URL` | – | `ldap://dc01.example.local:389` (with StartTLS) or `ldaps://dc01.example.local:636` |
| `AD_BIND_DN` | – | Read-only account, e.g. `CN=svc_notiflag,OU=Service Accounts,DC=example,DC=local` |
| `AD_BIND_PASSWORD` | – | Its password |
| `AD_BASE_DN` | – | Search base, e.g. `DC=example,DC=local` |
| `AD_ADMIN_GROUP` | `Notiflag-Admins` | Members of this group may sign in to the web UI. Set it explicitly |
| `AD_USER_FILTER` | enabled user accounts | LDAP filter for the users Notiflag knows |
| `AD_SYNC_SECONDS` | `300` | Interval of the directory sync |

Details and certificates: [Active Directory](active-directory.md).

### Entra ID

| Variable | Default | Meaning |
|---|---|---|
| `ENTRA_ENABLED` | `no` | `yes` = recipients by Entra group and Entra user |
| `ENTRA_TENANT_ID` | – | Tenant ID (a GUID, not a domain name) |
| `ENTRA_CLIENT_ID` | – | Application ID of the app registration in your own tenant |
| `ENTRA_CERT_PATH` | `/run/secrets/entra.pem` | Private key and certificate in the container; created by `setup-entra.sh` |
| `ENTRA_SYNC_MINUTES` | `15` | How often the members of the groups in use are read again (5 to 1440) |

Set-up step by step: [Entra ID](entra-id.md).

### License, hub, Microsoft 365

| Variable | Meaning |
|---|---|
| `LICENSE_KEY` | License key (`SBL-…`), needed from 11 PCs without a hub. See [License](license.md) |
| `LICENSE_URL` | Another license portal (testing only) |
| `HUB_URL`, `HUB_TOKEN` | Connection to your IT service provider's hub. Always set both or neither, otherwise the server does not start. See [For IT service providers](service-provider-hub.md) |
| `M365_TENANT_ID`, `M365_CLIENT_ID`, plus `M365_CERT_PATH` (certificate) or `M365_CLIENT_SECRET` / `M365_CLIENT_SECRET_FILE` | Microsoft 365 service health (in development). With `ENTRA_ENABLED=yes`, `M365_TENANT_ID` is enough: app and certificate are shared. More `M365_*`: [guide](https://github.com/GerryCrooked/notiflag/blob/main/integrations/microsoft-365/README.md) |
