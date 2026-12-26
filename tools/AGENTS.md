# AGENTS.md

Instructions for contributing to the helper tools in `tools/`.

## Layout

| Tool | Language | Purpose |
| :-- | :-- | :-- |
| `uniffi_bindgen` | Rust | the `uniffi-bindgen` CLI |
| `store_upload` | Rust | store upload plans + Play/App Store/Microsoft Store publishers |
| `codesign` | Python | normalizes Apple `codesign` and `rcodesign` behind one interface |
| `payload_tree` | Python | copies payload trees out of sandboxes (materializes symlinks) |
| `pkg_pack` | Rust | portable `.pkg` assembly (XAR + BOM + odc-cpio payload) |
| `dmg_pack` | Rust | portable `.dmg` assembly (HFS+ image + compressed UDIF) |
| `msix_pack` | Python | assembles `.msix` archives (block map included) |
| `msix_bundle_pack` | Python | assembles `.msixbundle` archives |
| `msix_sign` | Java | signs MSIX with jsign-core (optional signtool wrapper) |
| `android_sign` | Java | jar-signs AABs |
| `macos_pkg` / `macos_dmg` | Python | payload extraction + pkgbuild/productbuild, hdiutil wrappers |
| `notarytool` | Python | notarize and staple macOS artifacts with Apple notarytool |
| `notary` | Rust | Notary API client for portable notarization (JWT + submit/wait) |
| `apple_profile` | Rust (library) | Shared Apple provisioning profile parsing/validation (used by `profile_check` and `secretctl`) |
| `ipa_verify` | Python | structural IPA check |

## Rust tools

- One `Cargo.toml` + committed `Cargo.lock` per tool; `edition = "2024"`.
- Prefer named module files (`client.rs`) over `client/mod.rs`.
- Declare a crate hub in `MODULE.bazel`:
  ```starlark
  crate.from_cargo(
      name = "<tool>_crates",
      cargo_lock = "//tools/<tool>:Cargo.lock",
      cargo_toml = "//tools/<tool>:Cargo.toml",
      incompatible_no_root_alias_targets = True,
      incompatible_no_root_crate_data = True,
      platform_triples = [...],
  )
  use_repo(crate, "<tool>_crates")
  ```
- `BUILD` uses `rust_binary`/`rust_test` with `@<tool>_crates//<crate>` deps.
- Test data read with `include_str!` must be listed in `compile_data`.

## Python tools

- `py_binary` with an explicit `main` (rules_python infers `<name>.py` otherwise).
- Import siblings through the package path (`from tools.<pkg>.<module> import x`);
  plain sibling imports fail on the runfiles path.
- Keep pure helpers importable so a `py_test` can cover them without OS tools.

## Testing

```sh
bazel test //tools/...
cargo test --manifest-path tools/<tool>/Cargo.toml   # fast Rust loop
```

- Prefer hermetic tests: fake HTTP servers, fake signer/uploader scripts,
  temporary archives.
- Never test with real credentials or the network in the default suite.
- OS-specific tests use `@unittest.skipUnless(sys.platform == "darwin", ...)` or
  `#[cfg(unix)]`.

## Conventions

- Secrets never in argv or files: read passwords from named env vars.
- Resolve Apple tools with `xcrun --find`; fall back to system paths only for
  OS tools (`pkgutil`, `hdiutil`).
- Add a tool to the matching toolchain in `toolchains/` (`packaging_toolchain.bzl`
  or `store_toolchain.bzl`) instead of hardcoding it in a rule.
