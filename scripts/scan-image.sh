#!/usr/bin/env bash
# Scans a server image for known vulnerabilities with Trivy, run as a pinned container image.
#   scripts/scan-image.sh oci-archive:image.tar
#   scripts/scan-image.sh docker://ghcr.io/gerrycrooked/notiflag:latest
# Lists high and critical findings; fails only on critical ones that have a fix. Exceptions go
# into .trivyignore (one CVE per line, with the reason and a review date in a comment above).
set -euo pipefail
source=${1:?image, e.g. oci-archive:image.tar}
# Pinned by digest. The Trivy action and images were compromised in March 2026; use a release
# published well after that and check it before changing this line.
TRIVY=aquasec/trivy:0.76.2@sha256:8f6bb947dbc528902e11f2f5be52f7b519f6a39d5d148f41166f2040499768fb
work=$(mktemp -d)
trap 'rm -rf -- "${work:?}"' EXIT
skopeo copy --quiet "$source" "docker-archive:$work/image.tar:notiflag:scan"
[ -f .trivyignore ] && cp .trivyignore "$work/" || : > "$work/.trivyignore"
trivy() {
  docker run --rm -v "$work:/work:ro" -v notiflag-trivy-cache:/root/.cache "$TRIVY" image \
    --input /work/image.tar --scanners vuln --ignorefile /work/.trivyignore --no-progress "$@"
}
trivy --severity HIGH,CRITICAL --exit-code 0
if ! trivy --skip-db-update --severity CRITICAL --ignore-unfixed --exit-code 1 --format table >/dev/null; then
  echo "::error::critical vulnerabilities with a fix in the image (see the list above); update the base image or document an exception in .trivyignore"
  exit 1
fi
echo "No critical vulnerabilities with a fix."
