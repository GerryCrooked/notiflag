<!-- Overview for hub.docker.com/r/notiflag/server. Pasted there by hand (Docker Hub, repository,
     "Edit" next to the overview); the short description is the first sentence below. -->
# Notiflag server

Outages and maintenance as a bar on every Windows PC – automatically from Zabbix, Checkmk, PRTG or any other monitoring.

Self-hosted: one small server with SQLite and a native Windows client. No cloud, no telemetry. The image contains the
server and the Windows installer `Notiflag.msi`, which the web UI hands out ready-configured for your server.

## Quick start

```bash
mkdir notiflag && cd notiflag
base=https://github.com/GerryCrooked/notiflag/releases/latest/download
curl -fsSL -O "$base/compose.yaml" -O "$base/setup.sh"
sh setup.sh            # creates .env with random tokens
docker compose up -d   # web UI on http://127.0.0.1:8080, sign in with ADMIN_TOKEN from .env
```

Put an HTTPS reverse proxy in front for real use. Update: `docker compose pull && docker compose up -d`.

## Tags

| Tag | Meaning |
|---|---|
| `0.10.0` | exactly this release |
| `0.10` | newest release of the 0.10 line |
| `latest` | newest release |

The same image is on `ghcr.io/gerrycrooked/notiflag`. Every image carries an SBOM and build provenance.

## Links

- Documentation: https://notiflag.de/en/docs/ (Deutsch: https://notiflag.de/doku/)
- Source and releases: https://github.com/GerryCrooked/notiflag
- License: AGPL-3.0-or-later
