#!/usr/bin/env bash
set -euo pipefail

: "${WINDOWS_STORE_CREDENTIALS:?set WINDOWS_STORE_CREDENTIALS to the Azure credentials JSON}"

"$STORE_UPLOAD" publish \
    --plan "$PLAN" \
    --credentials "$WINDOWS_STORE_CREDENTIALS"
