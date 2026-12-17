<!-- Generated with Stardoc: http://skydoc.bazel.build -->

The MSIX packaging toolchain.

<a id="msix_toolchain"></a>

## msix_toolchain

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/windows:toolchain.bzl", "msix_toolchain")

msix_toolchain(<a href="#msix_toolchain-name">name</a>, <a href="#msix_toolchain-bundle_pack">bundle_pack</a>, <a href="#msix_toolchain-pack">pack</a>, <a href="#msix_toolchain-sign">sign</a>)
</pre>

Provides the MSIX packaging executables.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="msix_toolchain-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="msix_toolchain-bundle_pack"></a>bundle_pack |  Tool that assembles .msixbundle archives.   | <a href="https://bazel.build/concepts/labels">Label</a> | optional |  `"@rust_xcross_toolkit//tools/msix_bundle_pack"`  |
| <a id="msix_toolchain-pack"></a>pack |  Tool that assembles .msix archives.   | <a href="https://bazel.build/concepts/labels">Label</a> | optional |  `"@rust_xcross_toolkit//tools/msix_pack"`  |
| <a id="msix_toolchain-sign"></a>sign |  Tool that signs .msix archives.   | <a href="https://bazel.build/concepts/labels">Label</a> | optional |  `"@rust_xcross_toolkit//tools/msix_sign"`  |


<a id="declare_msix_toolchain"></a>

## declare_msix_toolchain

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/windows:toolchain.bzl", "declare_msix_toolchain")

declare_msix_toolchain(<a href="#declare_msix_toolchain-name">name</a>, <a href="#declare_msix_toolchain-kwargs">**kwargs</a>)
</pre>

Declares a `msix_toolchain` together with its `toolchain()` target.

**PARAMETERS**


| Name  | Description | Default Value |
| :------------- | :------------- | :------------- |
| <a id="declare_msix_toolchain-name"></a>name |  Name of the resulting `toolchain` target.   |  none |
| <a id="declare_msix_toolchain-kwargs"></a>kwargs |  Forwarded to `msix_toolchain`, e.g. `pack` or `bundle_pack`.   |  none |


