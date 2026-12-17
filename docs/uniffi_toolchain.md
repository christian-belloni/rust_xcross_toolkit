<!-- Generated with Stardoc: http://skydoc.bazel.build -->

The UniFFI toolchain.

Rules read the `uniffi-bindgen` CLI through
`ctx.toolchains[UNIFFI_TOOLCHAIN_TYPE].uniffi_bindgen`. Toolchains only take
effect when registered by the root module; see `docs/toolchains.md`.

<a id="uniffi_toolchain"></a>

## uniffi_toolchain

<pre>
load("@rust_xcross_toolkit//toolchains:uniffi_toolchain.bzl", "uniffi_toolchain")

uniffi_toolchain(<a href="#uniffi_toolchain-name">name</a>, <a href="#uniffi_toolchain-uniffi_bindgen">uniffi_bindgen</a>)
</pre>

Provides the uniffi-bindgen CLI to the UniFFI rules.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="uniffi_toolchain-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="uniffi_toolchain-uniffi_bindgen"></a>uniffi_bindgen |  The uniffi-bindgen CLI.<br><br>It runs during the build, so it must be built for the exec platform, and it must expose the `generate` subcommand (typically via `uniffi::uniffi_bindgen_main()`). Either an executable rule or a filegroup with a single executable file.   | <a href="https://bazel.build/concepts/labels">Label</a> | required |  |


<a id="declare_uniffi_toolchain"></a>

## declare_uniffi_toolchain

<pre>
load("@rust_xcross_toolkit//toolchains:uniffi_toolchain.bzl", "declare_uniffi_toolchain")

declare_uniffi_toolchain(<a href="#declare_uniffi_toolchain-name">name</a>, <a href="#declare_uniffi_toolchain-uniffi_bindgen">uniffi_bindgen</a>, <a href="#declare_uniffi_toolchain-kwargs">**kwargs</a>)
</pre>

Declares a `uniffi_toolchain` together with its `toolchain()` target.

**PARAMETERS**


| Name  | Description | Default Value |
| :------------- | :------------- | :------------- |
| <a id="declare_uniffi_toolchain-name"></a>name |  Name of the resulting `toolchain` target.   |  none |
| <a id="declare_uniffi_toolchain-uniffi_bindgen"></a>uniffi_bindgen |  Label of the uniffi-bindgen executable.   |  none |
| <a id="declare_uniffi_toolchain-kwargs"></a>kwargs |  Forwarded to the underlying `toolchain` rule, e.g. `exec_compatible_with` or `target_settings`.   |  none |


