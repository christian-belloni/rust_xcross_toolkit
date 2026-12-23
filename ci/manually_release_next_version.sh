#!/usr/bin/env bash
# manually_release_next_version: cut the next patch release without waiting on
# CI prebuilt binaries, then build and attach every binary locally.
#
# Use it when GitHub runners are unavailable (or flaky):
#   1. bump the version references,
#   2. commit "Release X", tag vX and push,
#   3. cancel the tag-triggered Release run and dispatch release.yaml with
#      skip_tests=true and skip_binaries=true,
#   4. cross-compile every Rust tool for every platform and upload the
#      archives to the GitHub release.
#
# Prerequisites:
#   - a clean master (the pending work is committed; only CHANGELOG.md may be
#     pending and it is committed with the release),
#   - CHANGELOG.md already contains the "## <next version>" section,
#   - gh authenticated, bazel available, and a macOS host with Xcode
#     (the Windows and Linux targets are cross-compiled with the LLVM
#     toolchain, the same flags the release workflow uses).
#
# Usage: ci/manually_release_next_version.sh [--dry-run] [--version <x.y.z>]
#        [--skip-chart]
#        ci/manually_release_next_version.sh --binaries-only <tag>
#
# --binaries-only retries the last step for an already published release
# (e.g. after a build failure): it builds and attaches the binaries only.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"

DRY_RUN=0
BINARIES_ONLY=""
VERSION=""
SKIP_CHART=0
SKIP_RE_CHECK=0
while [ $# -gt 0 ]; do
    case "$1" in
        --dry-run) DRY_RUN=1 ;;
        --binaries-only)
            BINARIES_ONLY="${2:?--binaries-only needs a tag}"
            shift
            ;;
        --version)
            VERSION="${2:?--version needs a version}"
            shift
            ;;
        --skip-chart)
            SKIP_CHART=1
            ;;
        --skip-re-check)
            SKIP_RE_CHECK=1
            ;;
        *)
            echo "usage: $0 [--dry-run] [--version <x.y.z>] [--skip-chart] [--skip-re-check] [--binaries-only <tag>]" >&2
            exit 2
            ;;
    esac
    shift
done
if [ -n "$VERSION" ] && [ -n "$BINARIES_ONLY" ]; then
    echo "--version cannot be combined with --binaries-only" >&2
    exit 2
fi

run() {
    if [ "$DRY_RUN" = 1 ]; then
        echo "+ $*"
    else
        "$@"
    fi
}

# Rust tools and the platform flags the release workflow uses for each target.
# tool|target|binary name|packaged name|release asset prefix
TOOLS=(
    "uniffi-bindgen|//tools/uniffi_bindgen:uniffi_bindgen|uniffi_bindgen|uniffi-bindgen|uniffi-bindgen"
    "store_upload|//tools/store_upload:store_upload|store_upload|store_upload|store_upload"
    "pkg_pack|//tools/pkg_pack:pkg_pack|pkg_pack|pkg_pack|pkg_pack"
    "dmg_pack|//tools/dmg_pack:dmg_pack|dmg_pack|dmg_pack|dmg_pack"
    "notary|//tools/notary:notary|notary|notary|notary"
)
PLATFORMS=(
    "aarch64-apple-darwin:"
    "x86_64-apple-darwin:--platforms=@build_bazel_apple_support//platforms:macos_x86_64"
    "x86_64-unknown-linux-gnu:--platforms=@rules_rs//rs/platforms:x86_64-unknown-linux-gnu --extra_toolchains=@llvm//toolchain:all --@rules_rust//rust/settings:experimental_use_cc_common_link=True"
    "aarch64-unknown-linux-gnu:--platforms=@rules_rs//rs/platforms:aarch64-unknown-linux-gnu --extra_toolchains=@llvm//toolchain:all --@rules_rust//rust/settings:experimental_use_cc_common_link=True"
    "x86_64-pc-windows-gnullvm:--platforms=@rules_rs//rs/platforms:x86_64-pc-windows-gnullvm --extra_toolchains=@llvm//toolchain:all --@rules_rust//rust/settings:experimental_use_cc_common_link=True"
)

if [ -n "$BINARIES_ONLY" ]; then
    TAG="$BINARIES_ONLY"
    NEXT="${TAG#v}"
    echo "Attaching binaries to $TAG"
else
    # Next patch version, from MODULE.bazel.
    CURRENT=$(sed -n 's/^    version = "\([0-9]*\.[0-9]*\.[0-9]*\)",$/\1/p' MODULE.bazel | head -1)
    [ -n "$CURRENT" ] || { echo "cannot read the version from MODULE.bazel" >&2; exit 1; }
    if [ -n "$VERSION" ]; then
        NEXT="$VERSION"
    else
        NEXT=$(echo "$CURRENT" | awk -F. '{print $1"."$2"."$3+1}')
    fi
    echo "$NEXT" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$' || {
        echo "invalid version: $NEXT (expected x.y.z)" >&2
        exit 1
    }
    [ "$NEXT" != "$CURRENT" ] || { echo "already at $CURRENT" >&2; exit 1; }
    TAG="v$NEXT"
    echo "Releasing $CURRENT -> $NEXT"
fi
if [ "$DRY_RUN" = 0 ] && [ -z "$BINARIES_ONLY" ]; then
    # Only the changelog entry may be pending: it is committed with the release.
    pending=$(git status --porcelain | grep -v '^ M CHANGELOG.md$' || true)
    if [ -n "$pending" ]; then
        echo "the working tree is not clean (only CHANGELOG.md may be pending):" >&2
        echo "$pending" >&2
        exit 1
    fi
    grep -q "^## $NEXT " CHANGELOG.md || {
        echo "add the '## $NEXT' section to CHANGELOG.md first" >&2
        exit 1
    }
    [ -z "$(git rev-parse -q --verify "refs/tags/$TAG")" ] || { echo "$TAG already exists" >&2; exit 1; }
    if [ "$SKIP_CHART" = 0 ]; then
        tools/secret_store/helm/check.sh
    fi
    if [ "$SKIP_RE_CHECK" = 0 ]; then
        python3 ci/remote_execution_check.py
    fi
fi

if [ -n "$BINARIES_ONLY" ]; then
    :
else
# 1. Bump every version reference.
run python3 - "$CURRENT" "$NEXT" <<'PY'
import sys

current, next_version = sys.argv[1], sys.argv[2]
for path in ["MODULE.bazel", "README.md", "AGENTS.md", "docs/getting_started.md"]:
    text = open(path).read()
    # Only the module version in MODULE.bazel, all snippet references elsewhere.
    # The release URL carries both the tag and the file name: replace it first.
    limit = 1 if path == "MODULE.bazel" else -1
    text = text.replace("releases/download/v%s/" % current, "releases/download/v%s/" % next_version)
    text = text.replace('version = "%s"' % current, 'version = "%s"' % next_version, limit)
    text = text.replace("rust_xcross_toolkit-%s" % current, "rust_xcross_toolkit-%s" % next_version)
    open(path, "w").write(text)
path = "rust_xcross_toolkit/AGENTS.md"
text = open(path).read().replace("- **v%s is published**" % current, "- **v%s is published**" % next_version)
open(path, "w").write(text)
PY

# 2. Commit, tag and push.
run git add -A
run git commit -m "Release $NEXT"
run git tag "$TAG"
run git push origin master
run git push origin "$TAG"

# 3. Cancel the tag-triggered release and dispatch one without binaries.
if [ "$DRY_RUN" = 0 ]; then
    for _ in $(seq 1 30); do
        RUN=$(gh run list --workflow=release.yaml --limit 10 \
            --json databaseId,headBranch -q ".[] | select(.headBranch == \"$TAG\") | .databaseId" | head -1)
        [ -n "$RUN" ] && break
        sleep 5
    done
    if [ -n "${RUN:-}" ]; then
        gh run cancel "$RUN"
    fi
    gh workflow run release.yaml --ref master -f tag_name="$TAG" -f skip_tests=true -f skip_binaries=true
fi
fi # end of the release steps

# 4. Build every binary and attach it once the release exists.
DIST=$(mktemp -d)
trap 'rm -rf "$DIST"' EXIT

if [ "$DRY_RUN" = 0 ]; then
    for _ in $(seq 1 60); do
        gh release view "$TAG" >/dev/null 2>&1 && break
        sleep 5
    done

    # The registered uniffi toolchain is fetched by every build, so its archive
    # must exist for the new version before building anything. Seed it from the
    # previous release (this repository builds the CLI from source anyway).
    existing=$(gh release view "$TAG" --json assets -q '.assets[].name' 2>/dev/null | grep -c '^uniffi-bindgen-' || true)
    previous=$(git describe --tags --abbrev=0 "$TAG^" 2>/dev/null || true)
    if [ "$existing" = 0 ] && [ -n "$previous" ]; then
        seed=$(mktemp -d)
        gh release download "$previous" --pattern 'uniffi-bindgen-*.tar.gz' --dir "$seed" || true
        previous_version="${previous#v}"
        for file in "$seed"/*.tar.gz; do
            [ -e "$file" ] || continue
            mv "$file" "$seed/$(basename "${file/${previous_version}/${NEXT}}")"
        done
        gh release upload "$TAG" --clobber "$seed"/*.tar.gz || true
    fi
fi

for tool in "${TOOLS[@]}"; do
    IFS='|' read -r _ target bin name asset <<< "$tool"
    for platform in "${PLATFORMS[@]}"; do
        triple="${platform%%:*}"
        flags="${platform#*:}"
        out="$DIST/$triple"
        mkdir -p "$out"

        echo "Building $target for $triple"
        if [ "$DRY_RUN" = 1 ]; then
            echo "+ bazel build -c opt $target $flags"
            continue
        fi
        # shellcheck disable=SC2086 # the flags are word-split on purpose
        bazel build -c opt "$target" $flags

        files=()
        # The binary sits next to its BUILD target. The extension is decided by
        # the target triple: the output base may also hold a previous Windows
        # build's .exe next to the native binary.
        package="${target#//}"
        package="${package%%:*}"
        binary="bazel-bin/$package/$bin"
        case "$triple" in
            *windows*)
                cp "${binary}.exe" "$out/$name.exe"
                files+=("$name.exe")
                ;;
            *)
                cp "$binary" "$out/$name"
                files+=("$name")
                ;;
        esac
        cp LICENSE "$out/"
        files+=(LICENSE)
        tar -C "$out" -czf "$DIST/$asset-$NEXT-$triple.tar.gz" "${files[@]}"
    done
done

if [ "$DRY_RUN" = 0 ]; then
    gh release upload "$TAG" --clobber "$DIST"/*.tar.gz
fi
shopt -s nullglob
archives=("$DIST"/*.tar.gz)
echo "Attached ${#archives[@]} archives to $TAG"
