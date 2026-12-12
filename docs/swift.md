<!-- Generated with Stardoc: http://skydoc.bazel.build -->

Swift adapters for UniFFI generated bindings.

<a id="uniffi_swift_library"></a>

## uniffi_swift_library

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit:swift.bzl", "uniffi_swift_library")

uniffi_swift_library(<a href="#uniffi_swift_library-name">name</a>, <a href="#uniffi_swift_library-library">library</a>, <a href="#uniffi_swift_library-module_name">module_name</a>, <a href="#uniffi_swift_library-deps">deps</a>, <a href="#uniffi_swift_library-kwargs">**kwargs</a>)
</pre>

Builds a `swift_library` for the Swift bindings generated from `library`.

The generated C FFI module (header + modulemap + static library) is wired in
as well, so the resulting target is ready to use from an application.


**PARAMETERS**


| Name  | Description | Default Value |
| :------------- | :------------- | :------------- |
| <a id="uniffi_swift_library-name"></a>name |  Name of the resulting `swift_library`.   |  none |
| <a id="uniffi_swift_library-library"></a>library |  An `uniffi_library` target that generated Swift bindings.   |  none |
| <a id="uniffi_swift_library-module_name"></a>module_name |  Swift module name; must match the UniFFI module name.   |  none |
| <a id="uniffi_swift_library-deps"></a>deps |  Additional Swift dependencies.   |  `[]` |
| <a id="uniffi_swift_library-kwargs"></a>kwargs |  Forwarded to `swift_library`.   |  none |


