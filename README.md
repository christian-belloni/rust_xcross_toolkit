# UniFFI rules for Bazel

Bazel rules for [UniFFI](https://mozilla.github.io/uniffi-rs/), the code
generation library that exposes a Rust library to Swift, Kotlin, Python and
Ruby.

This ruleset is part of `rust_xcross_toolkit`. It generates foreign-language
bindings from a Rust library built with [rules_rs](https://github.com/hermeticbuild/rules_rs)
and wires them into the corresponding native rules.

> **Status:** early. Swift and Kotlin/JVM are supported binding targets. APIs
> may change without notice.

## Installation

Add the module to your `MODULE.bazel`:

```starlark
bazel_dep(name = "rust_xcross_toolkit", version = "0.0.0")
```

The `uniffi-bindgen` CLI is built from source through `rules_rs`'s
`crate.from_cargo`. Declare a crate hub for it in your root module and register
the toolchain:

```starlark
crate = use_extension("@rules_rs//rs:extensions.bzl", "crate")
crate.from_cargo(
    name = "uniffi_bindgen_crates",
    cargo_lock = "@rust_xcross_toolkit//tools/uniffi_bindgen:Cargo.lock",
    cargo_toml = "@rust_xcross_toolkit//tools/uniffi_bindgen:Cargo.toml",
    platform_triples = ["aarch64-apple-darwin", "x86_64-apple-darwin"],
)
use_repo(crate, "uniffi_bindgen_crates")

register_toolchains("@rust_xcross_toolkit//toolchains:default_uniffi")
```

## Usage

```starlark
load("@rust_xcross_toolkit//rust_xcross_toolkit:defs.bzl", "uniffi_kotlin_library", "uniffi_library", "uniffi_swift_library")

uniffi_library(
    name = "math",
    srcs = ["src/lib.rs"],
    crate_name = "math",
    compile_data = ["Cargo.toml"],  # read by the uniffi proc-macros
    deps = ["@crates//:uniffi"],
)

uniffi_swift_library(
    name = "math_swift",
    library = ":math",
    module_name = "math",
)

uniffi_kotlin_library(
    name = "math_kotlin",
    library = ":math",
)
```

`uniffi_library` builds the Rust library, then runs `uniffi-bindgen generate`
for every requested language. Its outputs are exposed through `UniffiInfo`.

`uniffi_swift_library` turns those outputs into a `swift_library`, including a
`cc_import` for the C FFI header and static library plus a `swift_interop_hint`
for the generated modulemap.

`uniffi_kotlin_library` turns them into a `kt_jvm_library` with JNA on the
compile classpath and the shared library in its runfiles (the Kotlin bindings
call the native code through JNA). At runtime, point `jna.library.path` at the
runfiles directory containing the shared library.

## How it works

- **Library mode.** `uniffi-bindgen` reads metadata embedded in the compiled
  library. That metadata is platform- and architecture-independent, so bindings
  can be generated from a host build while the real artifacts are cross-compiled.
- **No Cargo workspace.** UniFFI normally uses `cargo metadata` to find each
  crate's `uniffi.toml` and UDL files. Bazel has no Cargo workspace, so the rules
  stage crate roots and pass a `[crate-roots]` global config instead.
- **Hermetic CLI.** The bindgen tool is built without the `cargo-metadata`
  feature, so it never shells out to Cargo, and formatting is disabled
  (`--no-format`) since formatters are not hermetic inputs.
- **One Rust compile per target.** Metadata lives in both the shared and static
  library, so Swift targets read it from the static archive they already link
  against; other languages read it from the shared library they already ship.
  A crate only compiles twice when it serves both kinds of consumer.
- **Depsets end to end.** Transitive crate roots and action inputs are depsets,
  and command lines are built with `ctx.actions.args()`.

## Performance

The rules follow Bazel's [performance guidelines](https://bazel.build/rules/performance)
for rulesets: transitive data is published as depsets, depsets are not flattened
except to render the TOML config, and action inputs stay depsets.

A synthetic canary profiles analysis of a 50-deep dependency chain:

```sh
tests/performance/profile.sh
```

## Repository layout

```
rust_xcross_toolkit/   public rules and private implementation
toolchains/            uniffi_toolchain definition
tools/uniffi_bindgen/  the uniffi-bindgen CLI crate
examples/hello_world/  Swift and Kotlin end-to-end example
tests/                 smoke tests
```

## Development

```sh
bazel test //...
```

## Known limitations

- Swift and Kotlin/JVM adapters are implemented; Android, Python and Ruby
  adapters are not yet.
- UDL-based crates are accepted (`udl` attribute) but proc-macros are the
  supported path.
- On macOS, the hermetic LLVM C++ toolchain reports an unversioned target
  triple, so the Swift adapter adds an explicit deployment target
  (`minimum_os_version`, default `12.0`).
- `swift_test` (and Swift binaries in general) additionally need an Apple C++
  toolchain: with the LLVM toolchain that Rust uses, rules_swift's internal
  tools cannot link the Swift runtime. The example's Swift test is therefore
  tagged `manual`. `kt_jvm_test` runs normally.
- The crate hub for the bindgen tool must be declared by the root module; a
  module extension cannot call another module extension.
