---
id: server
title: Install and run the server
description: Install the Notiflag server with Docker, make it reachable over HTTPS, apply updates and back up your data – everything for day-to-day operation.
lang: en
slug: server-installation
order: 3
---

# Install and run the server

The Notiflag server is a single container with a SQLite database. It needs an HTTPS reverse proxy in front and
nothing else.

## Requirements

| | |
|---|---|
| Operating system | Linux with Docker Engine and Docker Compose (plugin `docker compose`) |
| Size | A small VM is enough; the database grows with the number of messages, not of PCs |
| Inbound | HTTPS (443) at the reverse proxy: from all Windows PCs and from the monitoring systems that send messages |
| Outbound | only when used: license portal `licensestatusbar.it-klein.com` (with `LICENSE_KEY`), your service provider's hub (`HUB_URL`), Microsoft (`login.microsoftonline.com`, `graph.microsoft.com` for Entra ID and Microsoft 365), your domain controller (Active Directory) |
| Certificate | One the Windows PCs trust (public, or from your internal CA) |

## Installation

No checkout and no build needed: `compose.yaml` and `setup.sh` from the
[latest release](https://github.com/GerryCrooked/notiflag/releases/latest) are enough. The image contains the server and
the Windows installer `Notiflag.msi`.

```bash
mkdir notiflag && cd notiflag
base=https://github.com/GerryCrooked/notiflag/releases/latest/download
curl -fsSL -O "$base/compose.yaml" -O "$base/setup.sh" -O "$base/SHA256SUMS.txt"
sha256sum --ignore-missing -c SHA256SUMS.txt   # compose.yaml: OK, setup.sh: OK
sh setup.sh                                    # creates .env with random tokens, readable by you only
docker compose up -d
```

`setup.sh` never overwrites an existing `.env`. Keep the folder name: the data volume is called
`<folder>_status-data`, here `notiflag_status-data`. In another folder, Compose would start with an empty one.

### Image and version

| In `.env` | Default | Meaning |
|---|---|---|
| `NOTIFLAG_IMAGE` | `docker.io/notiflag/server` | Alternative: `ghcr.io/gerrycrooked/notiflag` (GitHub Container Registry, same image) |
| `NOTIFLAG_VERSION` | the release line of `compose.yaml`, e.g. `0.13` | `0.13` = newest 0.13.x, updated by `docker compose pull`; `0.13.0` = exactly this version |

Tags: `0.13.0` = exactly this release, `0.13` = newest of the release line, `latest` = newest release, `edge` = current
development state (GitHub Container Registry only, not for production). Every release image carries an SBOM and build
provenance and is checked for known vulnerabilities before it is published.

The web UI shows the exact version at the bottom left: release candidates as `0.13.0-rc.1`, the `edge` image as
`0.13.0-edge`, a server built from source (`compose.dev.yaml`) as `0.13.0-dev`.

### Build from source

```bash
git clone https://github.com/GerryCrooked/notiflag.git notiflag && cd notiflag
scripts/setup.sh
docker compose -f compose.yaml -f compose.dev.yaml up -d --build
```

A self-built server contains no Windows installer. Put `Notiflag.msi` at `/data/Notiflag.msi` in the volume (or
set `CLIENT_MSI`) so the **Computers** page offers the package – see [Windows client](windows-client.md#build-the-client).

### Installed from a checkout before 0.8.1

Up to 0.8.0, the installation started with `git clone`. Such installations keep working:

- **With a `compose.override.yaml` that sets `image:`** (the recommended way so far): nothing changes, your override
  still decides the image. You may delete the checkout, keep `.env`, `compose.override.yaml` and the folder, and put
  `compose.yaml` from the release next to them.
- **Built from source** (`docker compose up -d --build`): after `git pull`, `compose.yaml` pulls the published image
  instead. To keep building yourself, use `compose.dev.yaml` as shown above.

### First start

```bash
docker compose ps          # status "healthy"
curl http://127.0.0.1:8080/health
# ok
```

Sign in at `http://127.0.0.1:8080` with the `ADMIN_TOKEN` from `.env` (or with a directory account, see [Active
Directory](active-directory.md)). Every setting in `.env` is explained in [Configuration](configuration.md).

From another PC, signing in only works over **HTTPS**: the session cookie is `Secure`, so over `http://<server>:8080` the
browser drops it and you are back at the sign-in page. Set up the reverse proxy first, or use an SSH tunnel to `127.0.0.1`.

The container runs with a read-only file system, no capabilities and `no-new-privileges`; only `/data` is writable.

## HTTPS reverse proxy

The server speaks HTTP and by default listens on `127.0.0.1:8080` only. Put a reverse proxy with TLS in front.
Important:

- **Allow long requests.** Clients keep a connection open for up to 55 seconds (long-poll). A read timeout of at least
  60 seconds is needed; most proxies have that by default.
- **Set `X-Forwarded-For`.** The server logs the sender address of a silent alarm with it.
- **Do not buffer.** Responses are small; buffering only adds delay.

**Caddy** (gets the certificate itself):

```caddy
status.example.com {
    reverse_proxy 127.0.0.1:8080
}
```

**nginx**:

```nginx
server {
    listen 443 ssl;
    server_name status.example.com;
    ssl_certificate     /etc/ssl/status.example.com.crt;
    ssl_certificate_key /etc/ssl/status.example.com.key;

    location / {
        proxy_pass http://127.0.0.1:8080;
        proxy_set_header Host $host;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_read_timeout 75s;
        proxy_buffering off;
    }
}
```

If the proxy runs in another container, set `BIND_ADDRESS` in `.env` to an address it can reach, or put both
containers on the same Docker network.

**Who needs to reach the server?**

| From | Path |
|---|---|
| Windows clients | `/api/client/…`, `/api/sounds/…` |
| Monitoring, ticket systems, scripts | `/api/hooks/…` |
| Admins in the browser | everything else |

Cloud services (Azure Monitor, Jira Cloud, NinjaOne, Datto RMM …) send from the internet. To keep the web UI
internal, expose only `/api/hooks/` to the outside.

## Updating

```bash
docker compose pull && docker compose up -d
```

With the default `NOTIFLAG_VERSION`, this brings the newest version of the release line (for example every 0.10.x). For
a new release line, read the [release notes](https://github.com/GerryCrooked/notiflag/releases) first, then set
`NOTIFLAG_VERSION` in `.env` or take `compose.yaml` from the new release. With an exact version in `.env`, change
the number. **From source:** `git pull --ff-only && docker compose -f compose.yaml -f compose.dev.yaml up -d --build`.

The database is migrated automatically at start. Server and clients can be updated independently; update the
server first, then the clients (new MSI through your deployment tool). The **Computers** page marks clients older than
the installer of the server.

**Update notice:** when a newer release is out, the web UI shows signed-in admins "Version … available" above the
version number, with a link to this section and to the release notes. Nothing is installed automatically. The server
asks GitHub for the newest release every 6 hours; GitHub sees the server's address, nothing else is sent. Without
internet access or by policy: `UPDATE_CHECK=no` in `.env`.

**Before updating to 0.13.0:** from now on the server puts a backup into the data volume every day and keeps the last 7.
Plan disk space for them, each is at most about the size of the database (*Settings → Backup*, `0` switches it off).
Going back to 0.12, server and clients keep working, but without the offline message and without new backups. Saving
settings there drops the ones of the offline message.

**Before updating to 0.12.0:** from 0.12, rules can sit in folders, and monitoring rules can be switched off. Going back
to 0.11, switched-off monitoring rules apply again, and the first change to the rules of the silent alarm removes all of
their folders. Export the rules, or back up the database, before updating.

**Before updating to 0.11.0:** the rules of the silent alarm move from the settings into a table of their own at the
first start. Going back to 0.10 they are missing there: the standard settings apply until you update again or import the
rules exported before (*Settings → Silent alarm → Export*). Export them, or back up the database, before updating.

**Before updating to 0.10.0** (only with a connection to a [hub](service-provider-hub.md)): your service provider now only sees the
notification groups you share. Existing ones stay shared by the update; check them afterwards under *Settings → Groups*.
New ones are not shared. In the hub itself, every new message, rule and integration needs a chosen recipient.

When going back from 0.10 to 0.9, the [rules of the silent alarm](silent-alarm.md#rules-other-recipients-depending-on-who-raises-it)
are lost as soon as settings are saved there; the standard settings apply. Back up the database first.

**Before updating to 0.9.0:**

- **Nested AD groups now count.** A message to an AD group also reaches users who belong to it only through a subgroup.
  Check recipients, rules and notification groups that use AD groups. Signing in to the web UI stays limited to direct
  members of `AD_ADMIN_GROUP`.
- **Configuration errors** stop the start with one clear line in the log. Set `HUB_URL` and `HUB_TOKEN` only together.
- For Entra recipients bring server **and** clients to 0.9.0, see [Entra ID](entra-id.md).

**Before updating to 0.8.0:** check whether the data volume contains `statusbar.sqlite` but no `notiflag.sqlite` (an
installation from when Notiflag was called Statusbar). The server no longer finds that file on its own and would start
empty. Set `DATABASE_PATH=/data/statusbar.sqlite` in `.env` first. If your own
`compose.override.yaml` still has a service `statusbar`, rename it to `notiflag`. Update clients older than 0.6 to 0.7.1 before 0.8.0.

## Backup and restore

All data – messages, settings, logo, own sounds, groups, rules, integrations, computers – is in the database
`/data/notiflag.sqlite` in the volume `status-data`, plus any own language files in `/data/locales`. The `.env` file
with tokens, passwords and license key is not in the database: back it up separately. Without the tokens every client
has to be redeployed.

### In the web interface

Under **Settings → Backup** (from 0.13):

- **Download backup** gives you a file `notiflag-backup-<date>.nfbackup` with the state of this moment, taken while
  the server runs. It is always encrypted with a password (at least 10 characters; AES-256-GCM, key derived with
  PBKDF2-HMAC-SHA256 and 600,000 rounds). The password cannot be recovered – without it the backup is useless.
- **Backups on the server:** once a day the server saves a backup in `/data/backups` (another folder with
  `BACKUP_DIR`). The newest 7 are kept, adjustable; `0` turns this off. The files are ZIP archives with
  `manifest.json` and `notiflag.sqlite` and are **not encrypted** – like the database next to them. As they are in the
  same volume, they protect against mistakes, not against losing the server: download a backup regularly or also back
  up the volume somewhere else.
- **Restore a backup:** choose the file and its password, then **Check backup**. The server checks checksum, database
  and version and shows what the backup holds and what is there now. Only **Replace all data with this backup**
  changes anything: the current state is saved on the server first as *Before a restore* (the newest 5 are kept),
  then the backup replaces all data – without a restart. Desktops, the hub connection and Entra ID pick up the new
  state by themselves. Backups from the list on the server are restored the same way, so a mistake can be undone with
  the backup *Before a restore*.

Good to know:

- A backup of an older version can be restored and is brought up to date on the way. A backup of a newer version
  cannot: update the server first.
- Backups of a Notiflag server and of a [hub](service-provider-hub.md) cannot be restored into each other.
- The database brings back the installation ID of the license. That is right for a move; two servers restored from
  the same backup count as one installation, though.
- Uploaded backups may be at most 512 MB (`BACKUP_MAX_MB`). While taking or restoring a backup, the server briefly
  needs about two to three times the size of the database in memory; it stays reachable meanwhile.
- Whoever may sign in to the web interface may back up and restore. Every action is in the server log with the name,
  the password never.
- By API: see [API → Backup](api.md#backup).

### The whole volume

Also without the web interface, for example for a backup of the host:

```bash
docker compose stop
docker run --rm -v notiflag_status-data:/data -v "$PWD":/backup alpine \
  tar czf /backup/notiflag-data-$(date +%F).tgz -C /data .
docker compose start
```

The volume is named `<folder name>_status-data` (here `notiflag`); `docker volume ls` shows it. To restore: stop the
container, unpack the archive into the (empty) volume, start. Back up `.env` as well – without the tokens every
client has to be redeployed.

Without stopping, if `sqlite3` is installed on the host:
`sqlite3 <volume path>/notiflag.sqlite ".backup '/backup/notiflag.sqlite'"`.

## Moving the server

1. Back up the old server (see above), take `.env` along.
2. Install on the new server, restore the volume, start with the same `.env`. Or: start empty with the same `.env`
   and restore the downloaded backup under **Settings → Backup**.
3. Point the server's DNS name at the new address. Clients and monitoring notice nothing.

If the address changes, redeploy the MSI with `SERVERURL=<new>`: a running client picks up the new value within half
a minute.

## Logs and status

```bash
docker compose logs -f notiflag                         # everything
docker compose logs notiflag | grep "monitoring event"  # incoming monitoring events
```

`GET /health` answers `ok`, `GET /api/meta` returns version and name. The web UI shows the state of the license, the
hub connection and Microsoft 365 under **Settings** (sub-pages *General* and *Monitoring*).
