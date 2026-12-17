<!-- Generated with Stardoc: http://skydoc.bazel.build -->

Python adapters for UniFFI generated bindings.

<a id="uniffi_python_library"></a>

## uniffi_python_library

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/uniffi:python.bzl", "uniffi_python_library")

uniffi_python_library(<a href="#uniffi_python_library-name">name</a>, <a href="#uniffi_python_library-library">library</a>, <a href="#uniffi_python_library-deps">deps</a>, <a href="#uniffi_python_library-kwargs">**kwargs</a>)
</pre>

Builds a `py_library` for the Python bindings generated from `library`.

The generated Python module loads the shared library from its own
directory, so both are copied together and the directory is added to the
import path.

`library` must have been generated with a shared library, i.e. its
`languages` must include `python`.


**PARAMETERS**


| Name  | Description | Default Value |
| :------------- | :------------- | :------------- |
| <a id="uniffi_python_library-name"></a>name |  Name of the resulting `py_library`.   |  none |
| <a id="uniffi_python_library-library"></a>library |  An `uniffi_library` target that generated Python bindings.   |  none |
| <a id="uniffi_python_library-deps"></a>deps |  Additional Python dependencies.   |  `[]` |
| <a id="uniffi_python_library-kwargs"></a>kwargs |  Forwarded to `py_library`.   |  none |


