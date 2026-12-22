#!/usr/bin/env bash
# Checks the secret store Helm chart: config drift, lint and rendering.
set -euo pipefail

cd "$(dirname "$0")"

python3 chart_check.py

if ! command -v helm >/dev/null 2>&1; then
    echo "helm not found; skipped lint and template" >&2
    exit 0
fi

chart=secret-store
helm lint "$chart"
for values in "$chart"/ci/*-values.yaml; do
    echo "checking $(basename "$values")"
    helm lint "$chart" --values "$values"
    helm template secret-store "$chart" --values "$values" > /dev/null
done
