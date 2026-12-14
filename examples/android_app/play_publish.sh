#!/usr/bin/env bash
set -euo pipefail

: "${PLAY_SERVICE_ACCOUNT:?set PLAY_SERVICE_ACCOUNT to the service account JSON path}"

"$STORE_UPLOAD" publish \
    --plan "$PLAN" \
    --credentials "$PLAY_SERVICE_ACCOUNT" \
    --track "${PLAY_TRACK:-internal}"
