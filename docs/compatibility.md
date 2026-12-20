# Compatibility and versioning

`rust_xcross_toolkit` is versioned with [semver](https://semver.org). The
version lives in `MODULE.bazel` and is the version of the Bazel module.

## The public API

The 1.0 promise covers:

- every rule, macro, function and provider **documented in the generated
  reference pages** under `docs/`, and every symbol re-exported by a
  `defs.bzl` umbrella,
- the **documented fields** of those providers (fields not mentioned in a
  provider's docstring are internal),
- the **module extension tags** and **toolchain type labels** documented in the
  guides (`secrets.team(...)`, `register_toolchains("//toolchains/...")`,
  `SECRETCTL_*` variables).

Everything else is internal and may change in any release, including:

- files under `private/` packages and anything not documented in `docs/`,
- undocumented attributes, extra providers or extra output groups,
- the layout and names of helper tools under `tools/`,
- generated code and intermediate file names.

## What counts as a breaking change

MAJOR releases may:

- rename or remove a public rule, macro, attribute, extension tag or provider
  field,
- change an attribute default in a way that changes build outputs,
- require a newer Bazel version (the current minimum is declared as
  `bazel_compatibility` in `MODULE.bazel`).

MINOR releases add rules, attributes, provider fields and output groups, and
may change behaviour that was undocumented or marked *experimental*.
PATCH releases fix bugs without changing the public API.

Adding a field to a provider is not a breaking change: consumers should read
the fields they need rather than construct providers positionally.
Consumers should not depend on the order of files in a `depset` or on the
internal names of generated targets.

## Deprecation

A public API is deprecated in at least one MINOR release before it is removed:

1. its documentation gains a `Deprecated:` line naming the replacement,
2. where possible the implementation emits an analysis or execution warning,
3. it is removed no earlier than the next MAJOR release.

## Experimental features

New rules may be marked *experimental* in their documentation. Experimental
symbols are not covered by the compatibility promise and may change or
disappear in a MINOR release; when they become stable the documentation drops
the marker, which is a MINOR change.

## Platform support

Host support is a promise per tier, not per rule. The matrix below is what
the project verifies:

| Host | Support | What is verified |
| :-- | :-- | :-- |
| macOS (arm64, x86_64) | Supported | Host test suite, Apple packaging/signing/notarization, iOS simulator IPA, Android packaging, Windows MSIX |
| Linux (x86_64, arm64) | Supported | Host test suite for hermetic rules, Android packaging, Windows MSIX, store plans, portable Apple packaging (`rcodesign`, `pkg_pack`, `dmg_pack`) |
| Windows (x86_64) | Best effort | MSIX packaging, store plans and Rust tools; the Windows test leg is not gated in CI |

Apple *native* packaging tools (`codesign`, `pkgbuild`, `productbuild`,
`hdiutil`, `notarytool`) only exist on macOS; other hosts use the portable
toolchain. Platform-specific examples are tagged `manual` and need the flags
shown in their READMEs (Android SDK, iOS platform, macOS host).

Bazel support: the version declared in `bazel_compatibility` in
`MODULE.bazel` (currently Bazel 8.7 or newer). Raising the minimum is a MAJOR
change.

## Release channels

Releases are GitHub releases with a source archive and prebuilt toolchain
binaries per platform. Until the module is on the Bazel Central Registry,
consumers install it with `archive_override` as shown in the README.
