# Changelog

## 0.1.0 (unreleased)

Initial release.

- UniFFI binding rules for Swift, Kotlin/JVM, Android and Python
- `uniffi_library` macro and `UniffiInfo` provider
- `uniffi_toolchain` providing the `uniffi-bindgen` CLI, built from source with `rules_rs`
- Hermetic crate-root staging and a `cargo metadata`-free bindgen CLI
- Examples with executable tests for macOS/Swift, Kotlin/JVM, Android (hermetic emulator), iOS (XCUITest) and Python
