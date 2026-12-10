#!/usr/bin/env bash
# Profiles Starlark analysis of the performance canary.
#
# Usage: tests/performance/profile.sh [target]
set -euo pipefail

target="${1:-//tests/performance:chain_49}"
out="${TMPDIR:-/tmp}/uniffi_starlark_profile.gz"

cd "$(git rev-parse --show-toplevel)"

bazel build --nobuild --starlark_cpu_profile="$out" "$target" >/dev/null

echo "Starlark CPU profile written to: $out"

if command -v pprof >/dev/null 2>&1; then
    pprof -text -lines "$out" | head -25
elif command -v go >/dev/null 2>&1; then
    go tool pprof -text -lines "$out" | head -25
else
    echo "Install pprof (https://github.com/google/pprof) to inspect it:"
    echo "  pprof -text -lines $out"
fi
