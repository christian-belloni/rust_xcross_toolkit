# Changelog

## 2.0.4 (2026-12-26)

- `SECRETCTL_TLS_ROOTS=platform` (alias `system`) makes `secretctl` use the operating system trust store for the secret server (macOS Keychain, Windows certificate store, Linux system certificates); `ASC_TLS_ROOTS=platform` does the same for App Store Connect
- Default roots remain the built-in Mozilla WebPKI certificates; a pinned `SECRETCTL_CA_CERT` / `ASC_CA_CERT` takes precedence
- Enabled ureq's `platform-verifier` feature and documented the option

## 2.0.3 (2026-12-26)

- The macOS release binaries (`aarch64-apple-darwin`, `x86_64-apple-darwin`) are cross-compiled on Linux with the hermetic LLVM toolchain and macOS SDK (`.bazelrc` `cross_macos` config); the release workflow no longer uses macOS runners
- Documented cross-compiling to macOS from Linux in `docs/toolchains.md`

## 2.0.2 (2026-12-26)

- First-class macOS provisioning profile support: `MacAppStoreProfileInfo`, `MacDevelopmentProfileInfo` and `MacDirectProfileInfo` providers; `apple_signing`, `apple_profile` and `apple_profile_setup` accept the `mac-app-store`, `mac-development` and `mac-direct` kinds and the `.provisionprofile` extension
- `profile_check` validates the profile kind (`--kind`) and prints the platform; a shared `tools/apple_profile` crate now holds the parser for `profile_check` and `secretctl`
- `secretctl apple profile` / `apple import` support macOS profiles (`MAC_APP_STORE`, `MAC_APP_DEVELOPMENT`, `MAC_APP_DIRECT`, `MAC_OS` bundle ids and devices, macOS certificate candidates) and `secretctl apple profile --all-devices` uses every device registered for the platform
- The prebuilt toolchain binaries, including `@secretctl_toolchain//:secretctl`, are runnable with `bazel run`
- New macOS profile fixtures, example targets and a `macos_application` test embedding a profile

## 2.0.1 (2026-12-25)

- Fix the dashboard login dropping the `session` cookie: `Set-Cookie` headers are now appended to a `HeaderMap` instead of an array of tuples (axum's array `IntoResponseParts` inserts, so the `csrf` cookie replaced the `session` one)
- Regression test for the cookie headers

## 2.0.0 (2026-12-25)

- **Breaking**: updated to `rules_apple_codesign` 2.0.0, which uses the portable `rcodesign` backend on every host; the native Apple `codesign`/`productsign` backend and keychain identities are gone
- **Breaking**: Apple signing (`sign_macos`, `macos_pkg` signing, payload signing) now requires a PKCS#12 certificate and no longer passes `--identity` or `--keychain` to the codesign wrapper
- `AppleSigningInfo` no longer carries `identity`/`keychain`; `signing_info_from_apple` converts it without them
- `identity` and `keychain` on `signing_config`/`apple_signing_config` are deprecated no-ops for Apple signing
- Refreshed Cargo lockfiles for all tools and the multi_crate example

## 1.1.3 (2026-12-23)

- A top-level `uniffi.toml` now applies to every UniFFI crate in the dependency tree, not only the crate that declares it
- New `examples/uniffi_tree` regression test for the multi-crate configuration

## 1.1.2 (2026-12-23)

- Hermetic C libraries for bzip2, lzma and zstd (latest BCR versions), removing their non-hermetic build-script warnings
- Remote-execution audit: the native store toolchain is constrained to macOS, remote-eligible actions no longer inherit the host shell environment, and `ci/remote_execution_check.py` guards both in CI and in the release preflight
- CI badge in the README

## 1.1.1 (2026-12-23)

- The x86_64 macOS binaries are cross-compiled inside the arm64 macOS job, so the release needs one macOS runner instead of two

## 1.1.0 (2026-12-23)

- Artifact attestations for container images (per architecture and the joined manifest), freshly built tool binaries and the source archive; unattested binaries are rebuilt before reuse
- Helm chart for the secret store, with a `/healthz` endpoint, config drift checks and a GHCR image default
- Prebuilt toolchains are registered per platform and constrained to the execution platform, making remote execution safe
- `rules_apple_codesign` extracted as a standalone public module for Apple codesigning
- The release workflow builds every changed binary in one job per platform and publishes multi-arch container images

## 1.0.15 (2026-12-23)

- Verification release for the container image pipeline with the corrected GHCR permissions; no functional changes

## 1.0.14 (2026-12-22)

- Container images get a signed artifact attestation (`actions/attest`) with the `attestations: write` and `id-token: write` permissions
- Container pushes prefer a `GHCR_TOKEN` repository secret over `GITHUB_TOKEN`, for GHCR packages the Actions token cannot access

## 1.0.13 (2026-12-22)

- The release workflow publishes a multi-arch container image: amd64 and arm64 are built on native runners and joined into one manifest for the version tag and `latest`
- Container build fixes: a C/C++ toolchain, architecture-aware bazelisk, and a Debian 12 build stage matching the distroless runtime
- The Helm chart pulls `ghcr.io/christian-belloni/rust_xcross_toolkit/secret-store:v<appVersion>`
- `rules_apple_codesign` 1.0.2

## 1.0.12 (2026-12-22)

- Helm chart for the secret store (`tools/secret_store/helm/secret-store`): Deployment, Service, Ingress, PVC, ServiceAccount, rendered `config.json`, existing Secret and IRSA support
- `GET /healthz` endpoint, used by the chart's probes
- The release workflow publishes the secret store container image to GHCR with layer caching; added `.dockerignore`
- Chart drift checks (`helm/chart_check.py`, `check.sh`) in CI and in the release preflight (`--skip-chart`)
- Documented S3 storage configuration for Docker, Kubernetes and Helm

## 1.0.11 (2026-12-21)

- Prebuilt uniffi, packaging and store toolchains are registered per platform and constrained to the OS/CPU of their binary, so remote execution picks the matching binary instead of failing with `Exec format error`
- `rules_apple_codesign` 1.0.1: the `rcodesign` binary is selected for the execution platform

## 1.0.10 (2026-12-21)

- The release workflow builds every changed (tool, platform) binary in one matrix capped at 6 concurrent jobs, and one attach job publishes or reuses the assets
- Release tooling: `ci/binaries.py` (metadata and matrix), `ci/package_binary.py`, `ci/attach_binaries.py`
- This release forces a full binary rebuild to exercise the new workflow

## 1.0.9 (2026-12-21)

- `macos_pkg` and `macos_dmg` accept a tree-artifact `.app` bundle (rules_apple `apple.experimental.tree_artifact_outputs`), not only a zipped archive
- `pkg_pack`, `dmg_pack`, `macos_pkg` and `macos_dmg` extract directory archives by copying the bundle into the payload

## 1.0.8 (2026-12-21)

- Packaging stages its work in Bazel-declared directories instead of `TMPDIR` (`pkg_pack`, `dmg_pack`, `macos_pkg`, `macos_dmg`)
- `store_upload` keeps its temporary altool home private (0700/0600) and removes it afterwards
- The App Store Connect client and the secret server share the same TLS-pinning helper (`ASC_CA_CERT` / `SECRETCTL_CA_CERT`)

## 1.0.7 (2026-12-21)

- Stapling stages the artifact in a declared work directory instead of `TMPDIR` (`notary` and `notarytool`), exposed as the `staging` output group of `notarize`
- The portable notary tool makes the artifact writable before rewriting it, and no longer uses a temporary directory

## 1.0.6 (2026-12-21)

- `notary staple` stages the artifact in a temporary directory and copies the stapled result back, fixing `I/O error: Permission denied` from `rcodesign staple` in the portable toolchain
- `notarytool` does the same for its rcodesign backend

## 1.0.5 (2026-12-21)

- `notarytool` staples rcodesign tickets in a temporary directory and copies the result back, so the portable backend never writes into the Bazel output tree

## 1.0.4 (2026-12-21)

- `notarytool` makes the notarized copy writable before stapling, fixing the `I/O error: Permission denied` from `rcodesign staple`
- Windows release binaries are cross-compiled on Linux runners (validated in the 1.0.3 release)

## 1.0.3 (2026-12-21)

- Document the `rules_apple_codesign` archive override consumers need until it is on the Bazel Central Registry
- Declare `rules_apple_codesign` 1.0.0 in `MODULE.bazel`
- Windows release binaries are cross-compiled on Linux runners instead of macOS

## 1.0.2 (2026-12-21)

- Apple codesigning and the Apple signing provider now live in the companion module `rules_apple_codesign` 1.0.0 (github.com/christian-belloni/rules_apple_codesign); the toolkit keeps the generic `SigningInfo`/`signing_config` and converts `AppleSigningInfo`
- The Apple signing docs moved to the companion module; the generic signing docs stay here
- The macOS packaging toolchain takes `codesign` from the `rules_apple_codesign` toolchain

## 1.0.1 (2026-12-21)

- Internal: rule implementations moved into `private/` packages for every rule package; public `.bzl` files re-export them
- `load()` visibility is now declared (and enforced) for private `.bzl` files
- No public API change

## 1.0.0 (2026-12-21)

- 1.0: the public Bazel API (documented rules, macros, provider fields, module-extension tags and toolchain labels) is stable under semver; see `docs/compatibility.md`
- Declared the host support matrix: macOS and Linux supported, Windows best effort, Bazel 8.7 or newer
- Added `SECURITY.md` with private vulnerability reporting
- `ASC_CA_CERT` pins App Store Connect TLS, closing the last open pinning finding
- Security audit triaged: every recorded finding is fixed, mitigated or explicitly accepted
- `ci/manually_release_next_version.sh` accepts `--version <x.y.z>` for non-patch releases and updates `docs/getting_started.md`
- Documentation cleanup: secret store status, agent notes and the compatibility page

## 0.9.0 (2026-12-20)

- `examples/full_stack` and a getting started guide: one example covering UniFFI, the secret store, codesigning, packaging, notarization and store uploads/status
- Apple signing material: `secretctl apple issue/profile/import/show`, p12 pairing, profile metadata, `apple_profile_setup`, and an App Store Connect client for certificates and profiles
- Secret store hardening: sliding token expiry, database-backed login limiting keyed by email and client address, CSRF tokens, audit hash chain with `verify-audit`, Postgres connection pool, session token in the platform keychain, per-secret encryption keys, an S3 credential chain (web identity, container, IMDSv2), optional TLS pinning, and `team remove` rotation with team-key fingerprints
- `apple_signing(require = ...)` fails early on missing material; the Android keystore check can match the Play upload certificate
- New environment variables `SECRETCTL_CREDENTIAL_STORE`, `SECRETCTL_CA_CERT` and `SECRETCTL_TEAM_KEY_FINGERPRINT`; `visibility` and `refresh` on the `secrets` extension
- The hybrid KEM combiner is documented, and unknown envelope versions are rejected
- Dependencies refreshed to the latest Bazel modules and Rust crates

## 0.8.1 (2026-12-20)

- Release process: every release starts with a security audit of the whole library, a documentation review and a dependency freshness check

## 0.8.0 (2026-12-20)

- New secret store: a zero-knowledge secrets service (`secret_store` server, `secretctl` client) for team and user credentials, with dashboards, Postgres/S3 backends and a Bazel extension that fetches and decrypts secrets at build time
- Post-quantum envelopes (ML-KEM-768 + X25519, AES-256-GCM), Argon2id-protected identities and admin re-wrap recovery
- Apple conventions infer Developer ID certificates, App Store Connect keys and provisioning profiles; Android conventions cover the keystore, per-alias key passwords and the Play service account; `keystore_check`/`profile_check` validate them before signing
- `signing_config` accepts password files as labels, and `secret_file` re-exports fetched secrets
- Pico CSS dashboards with a sidebar shell, team summary, status labels and flash feedback
- `manually_release_next_version.sh` cuts a release and attaches locally cross-compiled binaries

## 0.7.7 (2026-12-18)

- Portable notarization uploads the artifact to Apple's S3 location (two-phase Notary API upload) instead of posting it inline, which failed with 413 for real installers
- `ci/manually_release_next_version.sh` seeds the uniffi toolchain archive for the new version before building

## 0.7.6 (2026-12-18)

- Fix the release URL in the installation snippet (`v0.7.5` instead of `v0.7.4`)
- `ci/manually_release_next_version.sh` fixes (URL/tag replacement, binary paths) and a `--binaries-only` retry mode

## 0.7.5 (2026-12-18)

- Portable notarization uses the new `notary` client (Apple Notary API), so individual App Store Connect API keys work: they authenticate with `sub: user` and no issuer
- The toolchain variant packages (`//toolchains/{native,portable,portable_source_built}`) bundle every toolchain (macOS packaging, store, MSIX, Android), so one `register_toolchains("...:all")` selects a whole variant; the signtool signer is exec-constrained to Windows
- Release binaries are built with `-c opt`
- The release workflow accepts `skip_binaries`, and `ci/manually_release_next_version.sh` cuts a release and attaches locally cross-compiled binaries when CI runners are unavailable

## 0.7.4 (2026-12-18)

- `dmg_pack` (Rust) builds `.dmg` images on any host (HFS+ via `fstool`, compressed UDIF via `udif`), so the portable packaging toolchain no longer needs `hdiutil`
- Notarization is portable: `tools/notarytool` has a native (`notarytool`) and a portable (`rcodesign`) backend, selected by the toolchain
- `//toolchains/{native,portable,portable_source_built}` re-export each toolchain variant (packaging and store), so `register_toolchains("//toolchains/<variant>:all")` registers a whole variant
- The store toolchain defaults to the prebuilt `store_upload`; `source_built_store_upload` builds it from source
- Binaries that were never published are rebuilt instead of silently skipped

## 0.7.3 (2026-12-18)

- `pkg_pack` (Rust) assembles `.pkg` product archives on any host (XAR + BOM + odc-cpio payload), so the portable macOS packaging toolchain no longer needs `pkgbuild`/`productbuild`
- Prebuilt binaries are published for every Rust tool (`uniffi-bindgen`, `store_upload`, `pkg_pack`); change detection and the release jobs are per tool, so unchanged binaries are reused
- `portable_macos_packaging` uses the prebuilt `pkg_pack`; `portable_source_built_toolchain` builds the tools from source
- Sandboxed payload trees are materialized before packaging or signing, fixing `pkgbuild` archiving symlinks instead of files and rcodesign failing on read-only outputs
- rcodesign verification accepts ad-hoc signatures (which `rcodesign verify` cannot check)

## 0.7.2 (2026-12-18)

- Apple signing goes through a `codesign` toolchain wrapper: the macOS packaging toolchain is instantiable with native `codesign` or portable `rcodesign`, and both instances are registered
- `sign_macos` signs pkg, dmg and app artifacts with either backend; the signing extension provides a prebuilt `rcodesign` for the host
- `macos_pkg` and `macos_dmg` accept `application_signing` to re-sign the payload before packaging; payload signing, product signing and verification are separate actions
- `notarize` marks its input graph with the `notarizing` build setting and checks the artifact with the codesign wrapper (including the app inside dmg and pkg artifacts) before submitting
- rcodesign signing mirrors codesign's hardened runtime and refuses ad-hoc signing when no certificate is configured

## 0.7.1 (2026-12-17)

- Loading phase tests for the toolkit's `.bzl` files run in the e2e consumer
- `apple_support` and `llvm` are dev dependencies; consumers bring their own C/C++ and Apple toolchains
- Documentation no longer presents them as toolkit inputs

## 0.7.0 (2026-12-17)

- The `deploy` package is split into `packaging`, `signing` and `store`; rules are grouped by concern and platform (e.g. `packaging/apple.bzl`)
- All toolchains live in `//toolchains`: `uniffi_toolchain.bzl`, `packaging_toolchain.bzl` and `store_toolchain.bzl`
- Providers are split per package: `AppPackageInfo`/`AppMetadataInfo` (packaging), `SigningInfo` (signing), `StoreCredentialsInfo` (store)
- Documentation: balanced README with a single usage section (UniFFI, packaging, signing, store), corrected toolchain installation snippets and expanded limitations

## 0.6.9 (2026-12-17)

- Store status: App Store errors name the failing call, the capability check is reported as `compatibility_error` instead of failing the status (individual API keys cannot query provisioning endpoints), and `latest_build` includes the release train version
- The status tool reports Apple's response body and the server date on HTTP errors, and has a `token` subcommand to print a signed App Store Connect JWT
- CI tests are disabled on tag pushes while iterating on frequent releases

## 0.6.8 (2026-12-17)

- App Store JWT: individual API keys send `sub: "user"` instead of an empty issuer, fixing 401 errors in `appstore_status`

## 0.6.7 (2026-12-17)

- `store_status` never builds the inspected package: it reads the packaging providers only (`artifact` is mandatory, `artifact_details` is gone)
- Apple packages forward the bundle id and signing entitlements; the App Store capability check no longer needs the IPA
- Android packages forward the merged manifest (APK) or the `applicationId` read from `manifest_values` (AAB), so Play status no longer needs `identity`
- The status tool accepts `--entitlements` and `--manifest` metadata inputs

## 0.6.6 (2026-12-17)

- `store_status` can query a store by identity without building the app: `artifact` is optional and `artifact_details = False` reads only the artifact metadata
- The status tool accepts a missing `--artifact` and reports `"artifact": null`, skipping size, digest and the App Store capability check

## 0.6.5 (2026-12-17)

- App Store Connect credentials are unified: `appstore_credentials` replaces `notary_credentials` and serves both `notarize` and `appstore_upload`
- `StoreCredentialsInfo` moved to `deploy/providers.bzl` and accepts non-secret identifiers (`issuer_id`, `key_id`, `keychain_profile`) as literal values instead of environment variable names
- `issuer_id` is optional for individual API keys, and the App Store JWT omits an empty issuer claim

## 0.6.4 (2026-12-17)

- Store credentials moved to `credentials.bzl` with `play_credentials`, `appstore_credentials` and `microsoft_store_credentials` macros
- GitHub Actions in the release and test workflows updated to their current major versions

## 0.6.3 (2026-12-17)

- Docs workflow: update GitHub Actions (checkout, setup-python, configure-pages, upload-pages-artifact, deploy-pages) to their current major versions

## 0.6.2 (2026-12-17)

- Documentation: Kotlin and Android adapter pages, store status guide, Android and Apple packaging guides
- Corrected signing docs (shared `signing_config` load path, `password_path`) and stale version references
- The release process now includes a documentation review step

## 0.6.1 (2026-12-17)

- `rules_shell` is a regular dependency, so `store_status` loads from downstream modules

## 0.6.0 (2026-12-17)

- Read-only store status reports (`store_status`, `play_status`, `appstore_status`, `microsoft_store_status`) with a uniform JSON schema and a runnable `*_summary`
- Play, App Store and Microsoft Store status queries (latest build, review and release)
- App Store capability compatibility check against the bundle's entitlements

## 0.5.20 (2026-12-17)

- Fixed a crash in the notarization wait step (missing `sys` import)

## 0.5.19 (2026-12-17)

- Notarization is split into submit, wait and staple actions with distinct progress messages

## 0.5.18 (2026-12-17)

- Signing passwords can be read from a file path at execution time
- Apple signing and notarization support keychain-based credentials

## 0.5.17 (2026-12-17)

- macOS packaging preserves payload file permissions and symlinks

## 0.5.16 (2026-12-16)

- Notarization authenticates the `notarytool info` status poll

## 0.5.15 (2026-12-16)

- `macos_pkg` creates its temporary signing keychain once, so installer and application signing can be combined

## 0.5.14 (2026-12-16)

- `macos_pkg` verifies the payload after re-signing it

## 0.5.13 (2026-12-16)

- `macos_pkg` accepts `application_signing` to re-sign the payload inside-out (hardened runtime, timestamp, preserved entitlements)

## 0.5.12 (2026-12-16)

- `macos_pkg` signs the final product archive (not just the component)
- `macos_pkg` can verify bundle signatures (`verify = "signature" | "notarization"`)
- `macos_pkg` fails fast on a missing signing password and keeps keychain state in the sandbox

## 0.5.11 (2026-12-16)

- Notarization supports individual API keys (the issuer id is optional)

## 0.5.10 (2026-12-16)

- Notarization resolves symlinked inputs, which notarytool rejects

## 0.5.9 (2026-12-16)

- The macOS notarization tool reports notarytool and stapler errors

## 0.5.8 (2026-12-16)

- `rules_apple` is a regular dependency rather than a dev dependency

## 0.5.7 (2026-12-16)

- Apple packaging derives bundle ids and versions from rules_apple providers

## 0.5.6 (2026-12-16)

- Store upload macros use typed parameters and validate settings at analysis time
- The Play package name is derived from the APK/AAB manifest

## 0.5.5 (2026-12-16)

- Android signing accepts password files (`password_file` / `key_password_file`)
- Binary reuse detection only considers the Rust toolchain and bindgen crate hub in `MODULE.bazel`

## 0.5.4 (2026-12-16)

- AAB signing works with key aliases longer than 8 characters
- Binary reuse detection ignores the module version bump

## 0.5.3 (2026-12-16)

- The release pipeline reuses the previous release's `uniffi-bindgen` binaries when the tool's inputs are unchanged
- Android APK signing tools are supplied by the consumer; the default packaging toolchain stays hermetic for AAB signing

## 0.5.1 (2026-12-15)

- Documentation now describes the current state without development-phase wording or stale limitations

## 0.5.0 (2026-12-15)

- Consumer-facing and contributor `AGENTS.md` guides
- Credential acquisition documentation for signing and store uploads
- Documentation site published with MkDocs Material on GitHub Pages

## 0.4.0 (2026-12-15)

- `macos_pkg` can sign the installer with an optional Developer ID Installer identity
- macOS notarization rules (`notarize`, `notary_credentials`) using App Store Connect API keys, stapling by default, for both `.pkg` and `.dmg`
- App Store and Microsoft Store publisher tests
- MSIX packages and bundles now report their `artifact_kind`

## 0.3.0 (2026-12-15)

- Application packaging rules: Windows MSIX (bundles, App Installer, hermetic jsign signing, optional signtool), Android APK/AAB packaging and signing, the iOS IPA adapter, and macOS pkg/dmg
- Store upload planning and publishers for the Play Store, App Store (iOS and macOS) and Microsoft Store
- Prebuilt `uniffi-bindgen` binaries for macOS, Linux and Windows

## 0.2.0 (2026-12-12)

- Hardened the `uniffi_library` API: `shared_kwargs`/`static_kwargs`, argument
  validation, and `crate_root` renamed to `uniffi_toml`
- CI now runs an OS matrix (Linux, Windows, macOS) plus Android emulator and
  iOS simulator tests, and releases are gated on all tests passing
- Toolchain distribution improvements: namespaced bindgen crate hub, Windows
  exec triples, `dev_dependency` cleanup and a downstream consumer check
- `apple_support` added and Stardoc API documentation generated

## 0.1.0 (2026-12-12)

Initial release.

- UniFFI binding rules for Swift, Kotlin/JVM, Android and Python
- `uniffi_library` macro and `UniffiInfo` provider
- `uniffi_toolchain` providing the `uniffi-bindgen` CLI, built from source with `rules_rs`
- Hermetic crate-root staging and a `cargo metadata`-free bindgen CLI
- Examples with executable tests for macOS/Swift, Kotlin/JVM, Android (hermetic emulator), iOS (XCUITest) and Python
