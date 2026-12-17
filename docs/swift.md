<!-- Generated with Stardoc: http://skydoc.bazel.build -->

Swift adapters for UniFFI generated bindings.

<a id="uniffi_swift_library"></a>

## uniffi_swift_library

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/uniffi:swift.bzl", "uniffi_swift_library")

uniffi_swift_library(<a href="#uniffi_swift_library-name">name</a>, <a href="#uniffi_swift_library-library">library</a>, <a href="#uniffi_swift_library-deps">deps</a>, <a href="#uniffi_swift_library-module_name">module_name</a>, <a href="#uniffi_swift_library-modules">modules</a>, <a href="#uniffi_swift_library-kwargs">**kwargs</a>)
</pre>

Builds a `swift_library` for the Swift bindings generated from `library`.

UniFFI generates one Swift source and one C FFI module per crate in the
library. All Swift sources are compiled into a single Swift module, and the
FFI headers are exposed through one umbrella modulemap.


**PARAMETERS**


| Name  | Description | Default Value |
| :------------- | :------------- | :------------- |
| <a id="uniffi_swift_library-name"></a>name |  Name of the resulting `swift_library`.   |  none |
| <a id="uniffi_swift_library-library"></a>library |  An `uniffi_library` target that generated Swift bindings.   |  none |
| <a id="uniffi_swift_library-deps"></a>deps |  Additional Swift dependencies.   |  `[]` |
| <a id="uniffi_swift_library-module_name"></a>module_name |  Swift module name; defaults to `name`.   |  `None` |
| <a id="uniffi_swift_library-modules"></a>modules |  Crate/module names to expose; defaults to the crate names collected by `uniffi_library`.   |  `[]` |
| <a id="uniffi_swift_library-kwargs"></a>kwargs |  Forwarded to `swift_library`.   |  none |


