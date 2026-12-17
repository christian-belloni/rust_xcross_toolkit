#!/usr/bin/env bash
set -euo pipefail

: "${STATUS_FILE:?}"
: "${STORE_UPLOAD:?}"

exec "$STORE_UPLOAD" summary --input "$STATUS_FILE"
