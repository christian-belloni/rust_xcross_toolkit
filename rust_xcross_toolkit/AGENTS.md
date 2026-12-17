# AGENTS.md

Instructions for contributing to the **rules** in `rust_xcross_toolkit/` and a
handoff of the project's current state.

## Layout

```
defs.bzl              UniFFI umbrella exports
deploy/
  providers.bzl       AppPackageInfo, SigningInfo
  settings.bzl        (removed; the signing_password_path flag lives in deploy/BUILD)
  signing.bzl         shared signing_config (cert / keychain / password path)
  windows/            MSIX packaging, bundles, appinstaller, signing, toolchain
  android/            APK/AAB adapters, signing, toolchain
  apple/              ios_package, macos_pkg/dmg, notarization, toolchain
  store/              upload plans, publishers, status reports, toolchain
private/              implementation: aspects, bindgen helpers, repo rules
tools/                helper binaries (Rust, Python, Java)
examples/             hello_world, android_app, ios_app, python_app,
                      multi_crate, windows_app, macos_app
e2e/consumer/         downstream-consumption check (own MODULE)
tests/                smoke, change-detection and performance tests
ci/                   binaries_changed.py (release binary reuse)
docs/                 Stardoc targets + generated markdown + hand-written guides
```

## Build and test

```sh
bazel test //...                 # host suite (macOS host covers Swift/Apple)
./docs/update.sh                 # regenerate Stardoc markdown
buildifier -mode=fix <files>
go run github.com/rhysd/actionlint/cmd/actionlint@v1.7.12 .github/workflows/*.yaml
```

Platform examples are tagged `manual`:

```sh
bazel test --config=android_arm64 //examples/android_app:aab_test
bazel test //examples/ios_app:ui_test \
  --platforms=@build_bazel_apple_support//platforms:ios_sim_arm64 \
  --ios_simulator_device="iPhone 17 Pro" --ios_simulator_version=26.2
bazel build //examples/windows_app:hello_msix
bazel test //examples/macos_app:package_test
bazel test //examples/multi_crate/api:api_kotlin_test
bazel run --config=android_arm64 //examples/android_app:play_status_summary
```

## Conventions

- **Providers, not implicit state.** Transitive data is a `depset`; rule-local
  data may be lists/dicts. Document every provider field.
- **Hermetic tools only.** Executables come from a toolchain
  (`deploy/*/toolchain.bzl`). Apple tools resolve through
  `/usr/bin/xcrun --find <tool>`; `pkgutil`/`hdiutil` fall back to system paths.
- **Secrets.** Prefer `password_path` (file read at execution, never an action
  input) over `--action_env`; keychain-based Apple signing is supported. Actions
  that touch secrets are `no-cache`/`no-remote`.
- **Every packaging rule returns `AppPackageInfo`** (`artifact`, `metadata`,
  `platform`); `metadata["artifact_kind"]` is the discriminator
  (`msix`, `msixbundle`, `aab`, `apk`, `ipa`, `pkg`, `dmg`).
- **Edition 2024** for Rust.
- **Docs are generated.** After changing a rule docstring run `docs/update.sh`
  and commit the markdown. The site is built from `docs/` with MkDocs Material
  (`.github/workflows/pages.yaml`, deployed on tags).

## Adding or changing a rule

1. Implement under `deploy/<platform>/`, export the `.bzl` from that BUILD.
2. If it runs an executable, add it to the platform toolchain.
3. Add an example under `examples/` and a test that exercises it.
4. Add `bzl_library` + `stardoc` in `docs/BUILD`, run `docs/update.sh`.
5. `bazel test //...` and `buildifier -mode=check`.

## Starlark gotchas

- No `while` loops; BUILD files forbid `for` statements (use a macro).
- `Label("//...")` in a `.bzl` resolves against that `.bzl`'s repo.
- Macros cannot read providers; use extractor rules.
- Actions run from the execroot: pass execroot-relative paths to tools.
- Source files referenced across packages need `exports_files`.

## Tooling state (tools/)

Rust tools keep their own `Cargo.toml`/`Cargo.lock` and a `crate.from_cargo` hub
in `MODULE.bazel`; Python tools use package-style imports
(`tools.<pkg>.<module>`); Java tools are `java_binary`/`java_library`.
See `tools/AGENTS.md`.

Current helper tools:
- `uniffi_bindgen` (Rust): the bindgen CLI.
- `store_upload` (Rust): upload/publish plans and publishers for Play, App
  Store and Microsoft Store, plus read-only `status`/`summary` reports.
- `macos_pkg`/`macos_dmg` (Python): `.app` zip → `.pkg`/`.dmg`.
- `notarytool` (Python): submit / wait / staple.
- `msix_pack`, `msix_bundle_pack`, `msix_sign`, `android_sign`, `ipa_verify`.

## CI and releases

- `ci.yaml` runs only on `v*` tags and manual dispatch; `release.yaml` runs the
  test workflow first unless dispatched with `skip_tests=true`.
- On a release tag: cancel the tag-triggered CI/Release runs and dispatch
  `release.yaml --ref master -f tag_name=vX -f skip_tests=true` when skipping
  tests. The Docs workflow runs on tags and deploys to GitHub Pages.
- **Binaries are reused** when `ci/binaries_changed.py` reports no change in the
  bindgen crate hub (`MODULE.bazel`), `binary_repository.bzl`, or
  `tools/uniffi_bindgen/{Cargo.toml,Cargo.lock,src}`. Previous assets are copied
  under the new version names. `force_binaries=true` overrides.
- Release steps: bump `MODULE.bazel` version, `CHANGELOG.md`, README snippet,
  commit `Release X`, tag `vX`, push, then cancel/dispatch as above.
- Beware running `git commit` in parallel with file edits: a commit can absorb
  half-applied changes. Run edits first, then commit.

## Known issues / next steps

- **v0.6.0 release is incomplete**: the test-gated release run had failures on
  `macos-latest` and the iOS simulator job (both 15m01s, likely timeouts) and the
  parked Windows leg, so `Publish archive` was skipped; only the reused binaries
  were attached. Triage those jobs (or re-run them), then re-run the release.
- Windows test leg is parked: upstream `rules_rs` Windows bootstrap issue.
- macOS packaging tools are host-provided; a cross-platform path
  (`rcodesign`, `xar`+`bomutils`, `hfsprogs`/`libdmg-hfsplus`) is planned but
  not implemented.
- Store status compatibility is only computed for the App Store; Microsoft and
  Play sources are still open.
- Store listing/metadata sync (fastlane-like) is not implemented; only upload
  plans and status reports exist.
- Android feature modules, UDL/scaffolding and BCR publishing are unimplemented.
- `rules_shell` publishes no `bzl_library` for `sh_binary`, so `store/status.bzl`
  has no Stardoc page.
