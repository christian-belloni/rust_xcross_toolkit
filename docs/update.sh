#!/usr/bin/env bash
# Regenerates the API docs checked in under docs/.
set -euo pipefail

cd "$(dirname "$0")/.."

bazel build //docs:all

for f in bazel-bin/docs/*.md; do
    cp "$f" docs/
done
