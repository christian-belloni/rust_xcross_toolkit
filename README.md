# rust_xcross_toolkit

Cross-platform Rust tooling for [Bazel](https://bazel.build).

The toolkit currently provides rules for
[UniFFI](https://mozilla.github.io/uniffi-rs/), the code generation library
that exposes a Rust library to Swift, Kotlin, Python and Ruby. UniFFI is the
first piece implemented here, not the scope of the repository; further
cross-compilation support will be added over time.

> **Status:** early. Swift, Kotlin/JVM, Android and Python binding targets are
> supported. APIs may change without notice.

## Installation

Add the module to your `MODULE.bazel` and register the UniFFI toolchain:

```starlark
bazel_dep(name = "rust_xcross_toolkit", version = "0.1.0")

# Not on the Bazel Central Registry yet: fetch the GitHub release archive.
# The release notes include the `integrity` hash for the current version.
archive_override(
    module_name = "rust_xcross_toolkit",
    strip_prefix = "rust_xcross_toolkit-0.1.0",
    urls = ["https://github.com/christian-belloni/rust_xcross_toolkit/releases/download/v0.1.0/rust_xcross_toolkit-0.1.0.tar.gz"],
)

register_toolchains("@rust_xcross_toolkit//toolchains:default_uniffi")
```

The `uniffi-bindgen` CLI is built from source through `rules_rs`, so you also
need a registered Rust toolchain (the usual `rules_rs` setup). No crate hub
declaration is needed: the toolkit declares its own and the toolchain resolves
it from the toolkit's module.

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

`uniffi_android_library` and `uniffi_python_library` are also exported from
`defs.bzl`; see the examples below.

Multi-crate libraries are supported: `uniffi_library` collects every UniFFI
crate linked into the library with an aspect over the Rust dependency graph, so
no crate list is needed. `uniffi_swift_library` compiles all generated Swift
sources into one module and exposes each crate's C FFI module through an
umbrella modulemap.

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
- **Metadata from the linked artifact.** Swift targets read metadata from the
  static archive they link against; other languages read it from the shared
  library they ship.
- **Multi-crate.** An aspect over the Rust dependency graph collects every crate
  that depends on `uniffi`; bindings are generated for all of them, one module
  per crate.

## Repository layout

```
rust_xcross_toolkit/   public rules and private implementation
toolchains/            uniffi_toolchain definition
tools/uniffi_bindgen/  the uniffi-bindgen CLI crate
examples/hello_world/  Swift and Kotlin end-to-end example
examples/android_app/  Android APK + emulator test
examples/ios_app/      iOS app + UI test
examples/python_app/   Python test
examples/multi_crate/  two Rust crates with external types and features
e2e/consumer/          downstream-consumption check
tests/                 smoke tests
```

## Development

```sh
bazel test //...
```

## Known limitations

- Swift, Kotlin/JVM, Android and Python adapters are implemented; Ruby is not
  yet.
- UDL-based crates are accepted (`udl` attribute) but proc-macros are the
  supported path.
- Multi-crate discovery assumes each crate depends on `uniffi` directly;
  crates that re-export it must be listed in `crate_names`.
- Swift targets require an Apple C++ toolchain (`apple_support`). The hermetic
  LLVM toolchain is kept as a dependency for future cross builds but is not
  registered by default.

## License

[MIT](LICENSE)

