<!-- Generated with Stardoc: http://skydoc.bazel.build -->

The Android packaging toolchain.

<a id="android_packaging_toolchain"></a>

## android_packaging_toolchain

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/android:toolchain.bzl", "android_packaging_toolchain")

android_packaging_toolchain(<a href="#android_packaging_toolchain-name">name</a>, <a href="#android_packaging_toolchain-aab_sign">aab_sign</a>, <a href="#android_packaging_toolchain-apksigner">apksigner</a>, <a href="#android_packaging_toolchain-zipalign">zipalign</a>)
</pre>

Provides the Android packaging executables.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="android_packaging_toolchain-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="android_packaging_toolchain-aab_sign"></a>aab_sign |  Jar signer for AAB files.   | <a href="https://bazel.build/concepts/labels">Label</a> | optional |  `"@rust_xcross_toolkit//tools/android_sign:aab_sign"`  |
| <a id="android_packaging_toolchain-apksigner"></a>apksigner |  apksigner for APK signing (from the consumer's Android SDK).   | <a href="https://bazel.build/concepts/labels">Label</a> | optional |  `None`  |
| <a id="android_packaging_toolchain-zipalign"></a>zipalign |  zipalign for APK signing (from the consumer's Android SDK).   | <a href="https://bazel.build/concepts/labels">Label</a> | optional |  `None`  |


<a id="declare_android_packaging_toolchain"></a>

## declare_android_packaging_toolchain

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/android:toolchain.bzl", "declare_android_packaging_toolchain")

declare_android_packaging_toolchain(<a href="#declare_android_packaging_toolchain-name">name</a>, <a href="#declare_android_packaging_toolchain-kwargs">**kwargs</a>)
</pre>

Declares an `android_packaging_toolchain` and its `toolchain()` target.

**PARAMETERS**


| Name  | Description | Default Value |
| :------------- | :------------- | :------------- |
| <a id="declare_android_packaging_toolchain-name"></a>name |  Name of the resulting `toolchain` target.   |  none |
| <a id="declare_android_packaging_toolchain-kwargs"></a>kwargs |  Forwarded to `android_packaging_toolchain`.   |  none |


