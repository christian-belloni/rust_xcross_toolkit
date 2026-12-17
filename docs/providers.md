<!-- Generated with Stardoc: http://skydoc.bazel.build -->

Providers exposed by rust_xcross_toolkit.

<a id="UniffiInfo"></a>

## UniffiInfo

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/uniffi:providers.bzl", "UniffiInfo")

UniffiInfo(<a href="#UniffiInfo-crate_name">crate_name</a>, <a href="#UniffiInfo-crate_names">crate_names</a>, <a href="#UniffiInfo-crate_root_files">crate_root_files</a>, <a href="#UniffiInfo-crate_roots">crate_roots</a>, <a href="#UniffiInfo-ffi_header">ffi_header</a>, <a href="#UniffiInfo-ffi_modulemap">ffi_modulemap</a>,
           <a href="#UniffiInfo-kotlin_srcs">kotlin_srcs</a>, <a href="#UniffiInfo-python_srcs">python_srcs</a>, <a href="#UniffiInfo-ruby_srcs">ruby_srcs</a>, <a href="#UniffiInfo-shared_library">shared_library</a>, <a href="#UniffiInfo-static_library">static_library</a>, <a href="#UniffiInfo-swift_srcs">swift_srcs</a>)
</pre>

Information about UniFFI bindings generated from a Rust library.

**FIELDS**

| Name  | Description |
| :------------- | :------------- |
| <a id="UniffiInfo-crate_name"></a>crate_name |  The Rust crate name the bindings were generated for.    |
| <a id="UniffiInfo-crate_names"></a>crate_names |  Sorted list of every UniFFI crate in the library.    |
| <a id="UniffiInfo-crate_root_files"></a>crate_root_files |  Depset of files staged into crate root directories, transitively.    |
| <a id="UniffiInfo-crate_roots"></a>crate_roots |  Depset of (crate name, execroot-relative root path) tuples, transitively.    |
| <a id="UniffiInfo-ffi_header"></a>ffi_header |  Depset with the generated C FFI header (Swift), if any.    |
| <a id="UniffiInfo-ffi_modulemap"></a>ffi_modulemap |  Depset with the generated C FFI modulemap (Swift), if any.    |
| <a id="UniffiInfo-kotlin_srcs"></a>kotlin_srcs |  Depset of generated Kotlin sources.    |
| <a id="UniffiInfo-python_srcs"></a>python_srcs |  Depset of generated Python sources.    |
| <a id="UniffiInfo-ruby_srcs"></a>ruby_srcs |  Depset of generated Ruby sources.    |
| <a id="UniffiInfo-shared_library"></a>shared_library |  Depset with the compiled shared library, if any.    |
| <a id="UniffiInfo-static_library"></a>static_library |  Depset with the compiled static library, if any.    |
| <a id="UniffiInfo-swift_srcs"></a>swift_srcs |  Depset of generated Swift sources.    |


