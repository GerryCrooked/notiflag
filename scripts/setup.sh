#!/bin/sh
# Creates .env with fresh random tokens next to compose.yaml. Never overwrites an existing .env.
# Works in a checkout of the repository (scripts/setup.sh) and on its own next to compose.yaml
# from a release: sh setup.sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
if [ -f "$here/compose.yaml" ]; then dir=$here
elif [ -f "$here/../compose.yaml" ]; then dir=$(CDPATH= cd -- "$here/.." && pwd)
else echo "compose.yaml not found next to setup.sh" >&2; exit 1
fi
cd "$dir"
if [ -e .env ]; then
  echo ".env already exists in $dir - nothing changed."
  exit 0
fi
token() {
  if command -v openssl >/dev/null 2>&1; then openssl rand -hex 32
  else od -An -tx1 -N32 /dev/urandom | tr -d ' \n'
  fi
}
admin=$(token); client=$(token)
if [ ${#admin} -ne 64 ] || [ ${#client} -ne 64 ] || [ "$admin" = "$client" ]; then
  echo "Could not create random tokens." >&2; exit 1
fi
# Readable for the owner only, from the first byte on.
umask 077
if [ -f .env.example ]; then
  sed -e "s/^ADMIN_TOKEN=.*/ADMIN_TOKEN=$admin/" -e "s/^CLIENT_TOKEN=.*/CLIENT_TOKEN=$client/" .env.example > .env
else
  cat > .env <<ENV
# Notiflag server settings. All options: https://notiflag.de/en/docs/configuration/
HTTP_PORT=8080
BIND_ADDRESS=127.0.0.1
RUST_LOG=info

# Treat both like passwords. ADMIN_TOKEN signs in to the web UI, CLIENT_TOKEN is for the Windows clients.
ADMIN_TOKEN=$admin
CLIENT_TOKEN=$client

# Optional: pin an exact version instead of the newest of this release line (compose.yaml)
# NOTIFLAG_VERSION=0.13.0
# Optional: GitHub Container Registry instead of Docker Hub
# NOTIFLAG_IMAGE=ghcr.io/gerrycrooked/notiflag

# The web UI shows admins a notice when a new release is out; the server asks GitHub every 6 hours. Off: no
UPDATE_CHECK=yes
ENV
fi
chmod 600 .env
echo "Created $dir/.env. Start with:  docker compose up -d"
echo "Sign in at http://127.0.0.1:8080 with the ADMIN_TOKEN from .env (put HTTPS in front for real use)."
