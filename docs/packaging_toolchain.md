<!-- Generated with Stardoc: http://skydoc.bazel.build -->

The packaging toolchains: MSIX, Android and macOS.

<a id="android_packaging_toolchain"></a>

## android_packaging_toolchain

<pre>
load("@rust_xcross_toolkit//toolchains:packaging_toolchain.bzl", "android_packaging_toolchain")

android_packaging_toolchain(<a href="#android_packaging_toolchain-name">name</a>, <a href="#android_packaging_toolchain-aab_sign">aab_sign</a>, <a href="#android_packaging_toolchain-apksigner">apksigner</a>, <a href="#android_packaging_toolchain-zipalign">zipalign</a>)
</pre>

Provides the Android packaging executables (SDK tools from @androidsdk).

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="android_packaging_toolchain-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="android_packaging_toolchain-aab_sign"></a>aab_sign |  Jar signer for AAB files.   | <a href="https://bazel.build/concepts/labels">Label</a> | optional |  `"@rust_xcross_toolkit//tools/android_sign:aab_sign"`  |
| <a id="android_packaging_toolchain-apksigner"></a>apksigner |  Optional apksigner override; defaults to the Android SDK toolchain's.   | <a href="https://bazel.build/concepts/labels">Label</a> | optional |  `None`  |
| <a id="android_packaging_toolchain-zipalign"></a>zipalign |  Optional zipalign override; defaults to the Android SDK toolchain's.   | <a href="https://bazel.build/concepts/labels">Label</a> | optional |  `None`  |


<a id="macos_packaging_toolchain"></a>

## macos_packaging_toolchain

<pre>
load("@rust_xcross_toolkit//toolchains:packaging_toolchain.bzl", "macos_packaging_toolchain")

macos_packaging_toolchain(<a href="#macos_packaging_toolchain-name">name</a>, <a href="#macos_packaging_toolchain-codesign">codesign</a>, <a href="#macos_packaging_toolchain-dmg_pack">dmg_pack</a>, <a href="#macos_packaging_toolchain-notarize">notarize</a>, <a href="#macos_packaging_toolchain-pkg_pack">pkg_pack</a>, <a href="#macos_packaging_toolchain-staple">staple</a>)
</pre>

Provides the macOS packaging executables.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="macos_packaging_toolchain-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="macos_packaging_toolchain-codesign"></a>codesign |  Signing wrapper that normalizes Apple's codesign and rcodesign.   | <a href="https://bazel.build/concepts/labels">Label</a> | optional |  `"@rust_xcross_toolkit//tools/codesign:portable"`  |
| <a id="macos_packaging_toolchain-dmg_pack"></a>dmg_pack |  Tool that builds .dmg disk images.   | <a href="https://bazel.build/concepts/labels">Label</a> | optional |  `"@rust_xcross_toolkit//tools/macos_dmg"`  |
| <a id="macos_packaging_toolchain-notarize"></a>notarize |  Tool that notarizes and staples .pkg/.dmg files.   | <a href="https://bazel.build/concepts/labels">Label</a> | optional |  `"@rust_xcross_toolkit//tools/notarytool:native"`  |
| <a id="macos_packaging_toolchain-pkg_pack"></a>pkg_pack |  Tool that builds .pkg installers.   | <a href="https://bazel.build/concepts/labels">Label</a> | optional |  `"@rust_xcross_toolkit//tools/macos_pkg"`  |
| <a id="macos_packaging_toolchain-staple"></a>staple |  Optional tool that staples notarization tickets (e.g. rcodesign).   | <a href="https://bazel.build/concepts/labels">Label</a> | optional |  `None`  |


<a id="msix_toolchain"></a>

## msix_toolchain

<pre>
load("@rust_xcross_toolkit//toolchains:packaging_toolchain.bzl", "msix_toolchain")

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


<a id="declare_android_packaging_toolchain"></a>

## declare_android_packaging_toolchain

<pre>
load("@rust_xcross_toolkit//toolchains:packaging_toolchain.bzl", "declare_android_packaging_toolchain")

declare_android_packaging_toolchain(<a href="#declare_android_packaging_toolchain-name">name</a>, <a href="#declare_android_packaging_toolchain-kwargs">**kwargs</a>)
</pre>

Declares an `android_packaging_toolchain` and its `toolchain()` target.

**PARAMETERS**


| Name  | Description | Default Value |
| :------------- | :------------- | :------------- |
| <a id="declare_android_packaging_toolchain-name"></a>name |  Name of the resulting `toolchain` target.   |  none |
| <a id="declare_android_packaging_toolchain-kwargs"></a>kwargs |  Forwarded to `android_packaging_toolchain`.   |  none |


<a id="declare_macos_packaging_toolchain"></a>

## declare_macos_packaging_toolchain

<pre>
load("@rust_xcross_toolkit//toolchains:packaging_toolchain.bzl", "declare_macos_packaging_toolchain")

declare_macos_packaging_toolchain(<a href="#declare_macos_packaging_toolchain-name">name</a>, <a href="#declare_macos_packaging_toolchain-exec_compatible_with">exec_compatible_with</a>, <a href="#declare_macos_packaging_toolchain-tags">tags</a>, <a href="#declare_macos_packaging_toolchain-kwargs">**kwargs</a>)
</pre>

Declares a `macos_packaging_toolchain` and its `toolchain()` target.

**PARAMETERS**


| Name  | Description | Default Value |
| :------------- | :------------- | :------------- |
| <a id="declare_macos_packaging_toolchain-name"></a>name |  Name of the resulting `toolchain` target.   |  none |
| <a id="declare_macos_packaging_toolchain-exec_compatible_with"></a>exec_compatible_with |  Constraints on the execution platform; pass `["@platforms//os:macos"]` for the native toolchain, or nothing for a portable one.   |  `[]` |
| <a id="declare_macos_packaging_toolchain-tags"></a>tags |  Tags for the `toolchain()` target, e.g. `["manual"]` to keep wildcard builds from fetching its prebuilt binaries.   |  `[]` |
| <a id="declare_macos_packaging_toolchain-kwargs"></a>kwargs |  Forwarded to `macos_packaging_toolchain`.   |  none |


<a id="declare_msix_toolchain"></a>

## declare_msix_toolchain

<pre>
load("@rust_xcross_toolkit//toolchains:packaging_toolchain.bzl", "declare_msix_toolchain")

declare_msix_toolchain(<a href="#declare_msix_toolchain-name">name</a>, <a href="#declare_msix_toolchain-exec_compatible_with">exec_compatible_with</a>, <a href="#declare_msix_toolchain-kwargs">**kwargs</a>)
</pre>

Declares a `msix_toolchain` together with its `toolchain()` target.

**PARAMETERS**


| Name  | Description | Default Value |
| :------------- | :------------- | :------------- |
| <a id="declare_msix_toolchain-name"></a>name |  Name of the resulting `toolchain` target.   |  none |
| <a id="declare_msix_toolchain-exec_compatible_with"></a>exec_compatible_with |  Constraints on the execution platform; pass `["@platforms//os:windows"]` for the signtool-backed signer.   |  `[]` |
| <a id="declare_msix_toolchain-kwargs"></a>kwargs |  Forwarded to `msix_toolchain`, e.g. `pack` or `bundle_pack`.   |  none |


