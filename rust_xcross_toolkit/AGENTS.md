# AGENTS.md

Instructions for contributing to the **rules** in `rust_xcross_toolkit/`.

## Layout

```
defs.bzl              UniFFI umbrella exports
deploy/
  providers.bzl       AppPackageInfo, SigningInfo
  windows/            MSIX packaging, bundles, appinstaller, signing
  android/            APK/AAB adapters, signing
  apple/              ios_package, macos_pkg/dmg, notarization
  store/              upload plans (Play/App Store/Microsoft Store)
private/              implementation: aspects, bindgen helpers, repo rules
```

## Build and test

```sh
bazel test //...                 # host suite
./docs/update.sh                 # regenerate Stardoc markdown
buildifier -mode=fix <files>
```

Platform examples are tagged `manual`; see the root `AGENTS.md` for their
commands.

## Conventions

- **Providers, not implicit state.** Transitive data must be a `depset`; only
  rule-local data may be a list/dict. Document every provider field.
- **Hermetic tools only.** Rules never call `PATH` tools. Executables come from
  a toolchain (`deploy/*/toolchain.bzl`). Apple tools resolve through
  `/usr/bin/xcrun --find <tool>`.
- **Secrets via env.** Passwords come from `--action_env` plus
  `use_default_shell_env = True`; never argv or files. Mark such actions
  `no-cache`/`no-remote`.
- **Return `AppPackageInfo`** from every packaging rule so store/upload rules
  compose uniformly.
- **Edition 2024** for Rust.
- **Docs are generated.** Change a rule docstring, then run `docs/update.sh` and
  commit the markdown.

## Adding or changing a rule

1. Implement it under `deploy/<platform>/`, export the `.bzl` from that BUILD.
2. If it runs an executable, add it to the platform toolchain (never a hardcoded
   label in the rule).
3. Add an example under `examples/` and a test that exercises it (platform
   targets may be `manual`).
4. Add `bzl_library` + `stardoc` targets in `docs/BUILD`, run `docs/update.sh`.
5. `bazel test //...` and `buildifier -mode=check`.

## Starlark gotchas learned here

- No `while` loops; use `for`, recursion or a helper macro.
- BUILD files forbid `for` statements - put loops in a macro in a `.bzl`.
- Cross-package source files need `exports_files` (or package visibility).
- `Label("//...")` inside a `.bzl` resolves against the `.bzl`'s repo, not the
  caller's - use it for `select()` keys and toolchain types.
- Macros cannot read providers. Adapt a provider to native rules with an
  extractor rule (`private/extract.bzl`).
- Actions run from the execroot: tool flags that take output paths must use the
  execroot-relative path (`ctx.bin_dir.path + "/" + package + "/" + target`).
