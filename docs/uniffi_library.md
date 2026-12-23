<!-- Generated with Stardoc: http://skydoc.bazel.build -->

The core `uniffi_bindgen` rule and the `uniffi_library` macro.

<a id="uniffi_bindgen"></a>

## uniffi_bindgen

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/uniffi:uniffi_library.bzl", "uniffi_bindgen")

uniffi_bindgen(<a href="#uniffi_bindgen-name">name</a>, <a href="#uniffi_bindgen-deps">deps</a>, <a href="#uniffi_bindgen-crate_name">crate_name</a>, <a href="#uniffi_bindgen-crate_names">crate_names</a>, <a href="#uniffi_bindgen-languages">languages</a>, <a href="#uniffi_bindgen-library">library</a>, <a href="#uniffi_bindgen-static_library">static_library</a>, <a href="#uniffi_bindgen-udl">udl</a>,
               <a href="#uniffi_bindgen-uniffi_toml">uniffi_toml</a>)
</pre>

Generates foreign-language bindings for a compiled UniFFI Rust library.

Runs `uniffi-bindgen generate` for each requested language and exposes the
results through `UniffiInfo`. The compiled library must export UniFFI metadata,
which both `rust_shared_library` and `rust_static_library` do for crates using
the `uniffi` crate. Reading metadata from a static library lets Swift targets
avoid building the crate twice.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="uniffi_bindgen-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="uniffi_bindgen-deps"></a>deps |  Other UniFFI libraries this library depends on.   | <a href="https://bazel.build/concepts/labels">List of labels</a> | optional |  `[]`  |
| <a id="uniffi_bindgen-crate_name"></a>crate_name |  Rust crate name; also the UniFFI namespace.   | String | required |  |
| <a id="uniffi_bindgen-crate_names"></a>crate_names |  Other UniFFI crates linked into the library; must list every UniFFI crate in the compiled library.   | List of strings | optional |  `[]`  |
| <a id="uniffi_bindgen-languages"></a>languages |  Binding languages to generate: swift, kotlin, python, ruby.   | List of strings | optional |  `["swift"]`  |
| <a id="uniffi_bindgen-library"></a>library |  Compiled shared or static library to read UniFFI metadata from.   | <a href="https://bazel.build/concepts/labels">Label</a> | required |  |
| <a id="uniffi_bindgen-static_library"></a>static_library |  Optional additional static library to expose for native linking (Swift, Android).   | <a href="https://bazel.build/concepts/labels">Label</a> | optional |  `None`  |
| <a id="uniffi_bindgen-udl"></a>udl |  Optional UDL file for legacy UDL-based crates.   | <a href="https://bazel.build/concepts/labels">Label</a> | optional |  `None`  |
| <a id="uniffi_bindgen-uniffi_toml"></a>uniffi_toml |  The uniffi.toml of the crate; when set it applies to every UniFFI crate in the dependency tree.   | <a href="https://bazel.build/concepts/labels">Label</a> | optional |  `None`  |


<a id="uniffi_library"></a>

## uniffi_library

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/uniffi:uniffi_library.bzl", "uniffi_library")

uniffi_library(<a href="#uniffi_library-name">name</a>, <a href="#uniffi_library-crate_name">crate_name</a>, <a href="#uniffi_library-srcs">srcs</a>, <a href="#uniffi_library-languages">languages</a>, <a href="#uniffi_library-deps">deps</a>, <a href="#uniffi_library-uniffi_deps">uniffi_deps</a>, <a href="#uniffi_library-uniffi_crates">uniffi_crates</a>, <a href="#uniffi_library-uniffi_toml">uniffi_toml</a>,
               <a href="#uniffi_library-udl">udl</a>, <a href="#uniffi_library-static">static</a>, <a href="#uniffi_library-visibility">visibility</a>, <a href="#uniffi_library-shared_kwargs">shared_kwargs</a>, <a href="#uniffi_library-static_kwargs">static_kwargs</a>, <a href="#uniffi_library-kwargs">**kwargs</a>)
</pre>

Builds a Rust library together with its generated UniFFI bindings.

Both a shared and a static library target are declared, but Bazel only
builds what is actually requested. Swift bindings read metadata from and
link against the static library, so a Swift-only library never compiles the
crate twice.


**PARAMETERS**


| Name  | Description | Default Value |
| :------------- | :------------- | :------------- |
| <a id="uniffi_library-name"></a>name |  Name of the resulting `uniffi_bindgen` target.   |  none |
| <a id="uniffi_library-crate_name"></a>crate_name |  Rust crate name; also the UniFFI namespace.   |  none |
| <a id="uniffi_library-srcs"></a>srcs |  Rust sources.   |  none |
| <a id="uniffi_library-languages"></a>languages |  Binding languages to generate.   |  `["swift"]` |
| <a id="uniffi_library-deps"></a>deps |  Rust dependencies.   |  `[]` |
| <a id="uniffi_library-uniffi_deps"></a>uniffi_deps |  Other `uniffi_library` targets this library depends on.   |  `[]` |
| <a id="uniffi_library-uniffi_crates"></a>uniffi_crates |  Other UniFFI crates linked into this library. Must list every UniFFI crate in the compiled library so all generated modules are declared.   |  `[]` |
| <a id="uniffi_library-uniffi_toml"></a>uniffi_toml |  Optional `uniffi.toml` for the crate.   |  `None` |
| <a id="uniffi_library-udl"></a>udl |  Optional UDL file for legacy UDL-based crates.   |  `None` |
| <a id="uniffi_library-static"></a>static |  Also expose a static library when Swift bindings are not generated. Swift bindings always use a static library for linking.   |  `False` |
| <a id="uniffi_library-visibility"></a>visibility |  Visibility applied to every generated target.   |  `None` |
| <a id="uniffi_library-shared_kwargs"></a>shared_kwargs |  Extra attributes for the `_shared` Rust target, merged over `kwargs`.   |  `{}` |
| <a id="uniffi_library-static_kwargs"></a>static_kwargs |  Extra attributes for the `_static` Rust target, merged over `kwargs`.   |  `{}` |
| <a id="uniffi_library-kwargs"></a>kwargs |  Forwarded to both underlying rules_rs Rust rules.   |  none |


