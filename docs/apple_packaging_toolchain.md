<!-- Generated with Stardoc: http://skydoc.bazel.build -->

The macOS packaging toolchain.

<a id="macos_packaging_toolchain"></a>

## macos_packaging_toolchain

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/apple:toolchain.bzl", "macos_packaging_toolchain")

macos_packaging_toolchain(<a href="#macos_packaging_toolchain-name">name</a>, <a href="#macos_packaging_toolchain-dmg_pack">dmg_pack</a>, <a href="#macos_packaging_toolchain-notarize">notarize</a>, <a href="#macos_packaging_toolchain-pkg_pack">pkg_pack</a>)
</pre>

Provides the macOS packaging executables.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="macos_packaging_toolchain-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="macos_packaging_toolchain-dmg_pack"></a>dmg_pack |  Tool that builds .dmg disk images.   | <a href="https://bazel.build/concepts/labels">Label</a> | optional |  `"@rust_xcross_toolkit//tools/macos_dmg"`  |
| <a id="macos_packaging_toolchain-notarize"></a>notarize |  Tool that notarizes and staples .pkg/.dmg files.   | <a href="https://bazel.build/concepts/labels">Label</a> | optional |  `"@rust_xcross_toolkit//tools/notarytool:notarize"`  |
| <a id="macos_packaging_toolchain-pkg_pack"></a>pkg_pack |  Tool that builds .pkg installers.   | <a href="https://bazel.build/concepts/labels">Label</a> | optional |  `"@rust_xcross_toolkit//tools/macos_pkg"`  |


<a id="declare_macos_packaging_toolchain"></a>

## declare_macos_packaging_toolchain

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/apple:toolchain.bzl", "declare_macos_packaging_toolchain")

declare_macos_packaging_toolchain(<a href="#declare_macos_packaging_toolchain-name">name</a>, <a href="#declare_macos_packaging_toolchain-kwargs">**kwargs</a>)
</pre>

Declares a `macos_packaging_toolchain` and its `toolchain()` target.

The toolchain is restricted to macOS execution because it relies on
pkgbuild/productbuild/hdiutil.


**PARAMETERS**


| Name  | Description | Default Value |
| :------------- | :------------- | :------------- |
| <a id="declare_macos_packaging_toolchain-name"></a>name |  Name of the resulting `toolchain` target.   |  none |
| <a id="declare_macos_packaging_toolchain-kwargs"></a>kwargs |  Forwarded to `macos_packaging_toolchain`.   |  none |


