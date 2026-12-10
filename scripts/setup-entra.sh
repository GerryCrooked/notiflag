#!/bin/sh
# Creates the key pair for the Entra ID connection on the Notiflag server:
#   entra/entra.pem  private key (PKCS#8) + certificate, for the server. Never leaves this machine.
#   entra/entra.cer  public certificate (DER), for New-NotiflagEntraApp.ps1 -CertificatePath.
# Run it next to compose.yaml (or in a checkout: scripts/setup-entra.sh), as root so the file can
# be given to the container's user. Never overwrites an existing key.
#   sh setup-entra.sh [days]        # validity, default 730 (Entra allows at most 3 years for uploads)
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
if [ -f "$here/compose.yaml" ]; then dir=$here
elif [ -f "$here/../compose.yaml" ]; then dir=$(CDPATH= cd -- "$here/.." && pwd)
else echo "compose.yaml not found next to setup-entra.sh" >&2; exit 1
fi
cd "$dir"
days=${1:-730}
case $days in ''|*[!0-9]*) echo "days must be a number" >&2; exit 1 ;; esac
command -v openssl >/dev/null 2>&1 || { echo "openssl is needed" >&2; exit 1; }
if [ -e entra/entra.pem ]; then
  echo "entra/entra.pem already exists in $dir - nothing changed."
  echo "To replace it: upload the new certificate first, then swap the file, then remove the old certificate in Entra."
  exit 0
fi
# Readable for the owner only, from the first byte on.
umask 077
mkdir -p entra
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:3072 -out "$tmp/key.pem" 2>/dev/null
openssl req -new -x509 -key "$tmp/key.pem" -sha256 -days "$days" -subj "/CN=Notiflag server $(hostname)" \
  -out "$tmp/cert.pem" 2>/dev/null
cat "$tmp/key.pem" "$tmp/cert.pem" > entra/entra.pem
openssl x509 -in "$tmp/cert.pem" -outform DER -out entra/entra.cer
chmod 644 entra/entra.cer
# The server runs as uid 10001 in the container and needs to read the key, nobody else.
if [ "$(id -u)" = 0 ]; then
  chown 10001:10001 entra/entra.pem
  chmod 400 entra/entra.pem
else
  echo "Not root: entra/entra.pem belongs to $(id -un). Make it readable for uid 10001:" >&2
  echo "  sudo chown 10001:10001 $dir/entra/entra.pem && sudo chmod 400 $dir/entra/entra.pem" >&2
fi
thumb=$(openssl x509 -in "$tmp/cert.pem" -noout -fingerprint -sha1 | sed 's/.*=//; s/://g')
until=$(openssl x509 -in "$tmp/cert.pem" -noout -enddate | sed 's/.*=//')

mount='      - ./entra/entra.pem:/run/secrets/entra.pem:ro'
yaml="# Entra ID: the server's key, read-only (created by setup-entra.sh).
services:
  notiflag:
    volumes:
$mount"
if [ ! -e compose.override.yaml ]; then
  # Loaded by "docker compose" on its own, as long as no -f is given.
  printf '%s\n' "$yaml" > compose.override.yaml
  chmod 644 compose.override.yaml
  override="compose.override.yaml created with the mount. Check: docker compose config | grep -E 'entra.pem|image:'"
else
  # Never edit an existing override; it may pin another image (an :edge image has no Entra code
  # of this checkout) or reset the build.
  printf '%s\n' "$yaml" > compose.entra.yaml
  chmod 644 compose.entra.yaml
  override="compose.override.yaml exists, so the mount went into compose.entra.yaml. Either copy the line
     $mount
   into compose.override.yaml under services: notiflag: volumes:, or start with all files named, e.g.
     docker compose -f compose.yaml -f compose.override.yaml -f compose.entra.yaml up -d
   Check before starting (same -f list): docker compose ... config | grep -E 'entra.pem|image:'"
  if grep -q '^[[:space:]]*image:' compose.override.yaml; then
    override="$override
   Note: compose.override.yaml sets its own image. To run this checkout's code, leave it out of the -f list
   or the server runs without the Entra code."
  fi
fi

cat <<EOF
Created in $dir/entra:
  entra.pem  private key + certificate (server only, never copy it elsewhere)
  entra.cer  public certificate, valid until $until, SHA-1 thumbprint $thumb

1. $override
2. Copy entra.cer to the Windows admin PC and run there:
     .\\New-NotiflagEntraApp.ps1 -TenantId <tenant ID> -CertificatePath .\\entra.cer
   (for an existing app add -ClientId <application ID>)
3. In .env:
     ENTRA_ENABLED=yes
     ENTRA_TENANT_ID=<tenant ID>
     ENTRA_CLIENT_ID=<application ID>
   ENTRA_CERT_PATH defaults to /run/secrets/entra.pem.
4. docker compose up -d, then check the sign-in and the permissions:
     curl -s -X POST -H "Authorization: Bearer <ADMIN_TOKEN>" http://127.0.0.1:\${HTTP_PORT:-8080}/api/admin/entra/test
EOF
