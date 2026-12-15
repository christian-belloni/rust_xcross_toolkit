#!/usr/bin/env bash
set -euo pipefail

: "${APPSTORE_KEY_PATH:?set APPSTORE_KEY_PATH to the .p8 path}"
: "${APPSTORE_ISSUER_ID:?set APPSTORE_ISSUER_ID}"
: "${APPSTORE_KEY_ID:?set APPSTORE_KEY_ID}"

"$STORE_UPLOAD" publish \
    --plan "$PLAN" \
    --credentials "$APPSTORE_KEY_PATH" \
    --issuer-id "$APPSTORE_ISSUER_ID" \
    --key-id "$APPSTORE_KEY_ID"
