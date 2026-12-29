#!/usr/bin/env bash
# Uses an isolated workspace and never calls the browser preview's API.
set -euo pipefail
cd "$(dirname "$0")/.."
port="${JUSTRITE_TEST_PORT:-3599}"
export JUSTRITE_URL="http://127.0.0.1:$port"
if curl --silent --max-time 2 --output /dev/null "$JUSTRITE_URL/api/health"; then
    echo "Port $port in use. Set JUSTRITE_TEST_PORT to an unused loopback port." >&2
    exit 1
fi
export JUSTRITE_DATA="$(mktemp -d)"
unset JUSTRITE_PASSWORD JUSTRITE_EMPTY
bin="${CARGO_TARGET_DIR:-target}/release/justrite"
"$bin" "127.0.0.1:$port" &
server=$!
finish() {
    kill "$server" 2>/dev/null || true
    wait "$server" 2>/dev/null || true
    rm -rf -- "${JUSTRITE_DATA:?}"
}
trap finish EXIT
for i in {1..40}; do
    kill -0 "$server"
    if curl -sf "$JUSTRITE_URL/api/health" >/dev/null; then break; fi
    sleep 0.25
done
kill -0 "$server"
node tests/processing.mjs
bash tests/certificate.sh
cd web
npx playwright test
