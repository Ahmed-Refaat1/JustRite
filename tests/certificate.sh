#!/usr/bin/env bash
# Generate a disposable identity to verify the signature independently.
set -euo pipefail
base=${JUSTRITE_URL:-http://127.0.0.1:3599}
folder=$(mktemp -d)
trap 'rm -rf -- "$folder"' EXIT
cd "$folder"
openssl req -new -newkey rsa:2048 -nodes -x509 -days 1 -subj "/CN=JustRite Test Only" -keyout key.pem -out test.pem 2>/dev/null
openssl pkcs12 -export -in test.pem -inkey key.pem -passout pass:testing -out test.p12
id=$(curl -sf "$base/api/files" | node -e 'process.stdin.on("data",d=>process.stdout.write(JSON.parse(d).find(f=>f.kind==="pdf").id))')
curl -fsS "$base/api/files/$id" -o input.pdf
curl -sS --fail-with-body -F files=@input.pdf -F files=@test.p12 -F 'steps=[{"op":"certSign","options":{"password":"testing","reason":"Testing"}}]' "$base/api/process" -o signed.pdf || { cat signed.pdf; exit 1; }
pdfsig signed.pdf | tee report.txt
grep -q "Signature is Valid" report.txt
grep -q "Total document signed" report.txt
