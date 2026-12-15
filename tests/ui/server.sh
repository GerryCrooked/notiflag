#!/bin/sh
# A server with an empty database for the UI tests. Started and stopped by Playwright.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
data=$(mktemp -d)
trap 'rm -rf "$data"' EXIT INT TERM
export DATABASE_PATH="$data/notiflag.sqlite" LOCALES_DIR="$data/locales" UPDATE_CHECK=no
"${NOTIFLAG_SERVER:-$here/../../server/target/release/notiflag-server}" &
pid=$!
trap 'kill $pid 2>/dev/null; rm -rf "$data"' EXIT INT TERM
wait $pid
