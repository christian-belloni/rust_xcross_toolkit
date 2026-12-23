<!-- Generated with Stardoc: http://skydoc.bazel.build -->

The store upload toolchain.

<a id="store_upload_toolchain"></a>

## store_upload_toolchain

<pre>
load("@rust_xcross_toolkit//toolchains:store_toolchain.bzl", "store_upload_toolchain")

store_upload_toolchain(<a href="#store_upload_toolchain-name">name</a>, <a href="#store_upload_toolchain-upload">upload</a>)
</pre>

Provides the store upload executable.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="store_upload_toolchain-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="store_upload_toolchain-upload"></a>upload |  Store upload tool (all platforms).   | <a href="https://bazel.build/concepts/labels">Label</a> | optional |  `"@rust_xcross_toolkit//tools/store_upload"`  |


<a id="declare_store_upload_toolchain"></a>

## declare_store_upload_toolchain

<pre>
load("@rust_xcross_toolkit//toolchains:store_toolchain.bzl", "declare_store_upload_toolchain")

declare_store_upload_toolchain(<a href="#declare_store_upload_toolchain-name">name</a>, <a href="#declare_store_upload_toolchain-exec_compatible_with">exec_compatible_with</a>, <a href="#declare_store_upload_toolchain-tags">tags</a>, <a href="#declare_store_upload_toolchain-kwargs">**kwargs</a>)
</pre>

Declares a `store_upload_toolchain` and its `toolchain()` target.

**PARAMETERS**


| Name  | Description | Default Value |
| :------------- | :------------- | :------------- |
| <a id="declare_store_upload_toolchain-name"></a>name |  Name of the resulting `toolchain` target.   |  none |
| <a id="declare_store_upload_toolchain-exec_compatible_with"></a>exec_compatible_with |  Constraints on the execution platform.   |  `[]` |
| <a id="declare_store_upload_toolchain-tags"></a>tags |  Tags for the `toolchain()` target and its implementation, e.g. `["manual"]` to keep wildcard builds from fetching prebuilt binaries.   |  `[]` |
| <a id="declare_store_upload_toolchain-kwargs"></a>kwargs |  Forwarded to `store_upload_toolchain`.   |  none |


