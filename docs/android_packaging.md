<!-- Generated with Stardoc: http://skydoc.bazel.build -->

Android packaging adapters.

Wraps `android_binary` (APK) and `android_application` (AAB) outputs in
`AppPackageInfo`. Feature modules are not supported yet.

<a id="android_bundle"></a>

## android_bundle

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/android:packaging.bzl", "android_bundle")

android_bundle(<a href="#android_bundle-name">name</a>, <a href="#android_bundle-application">application</a>, <a href="#android_bundle-deploy_script">deploy_script</a>)
</pre>

Exposes an unsigned AAB from android_application as AppPackageInfo.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="android_bundle-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="android_bundle-application"></a>application |  android_application target.   | <a href="https://bazel.build/concepts/labels">Label</a> | required |  |
| <a id="android_bundle-deploy_script"></a>deploy_script |  Expose the generated deploy script in the deploy_script output group.   | Boolean | optional |  `False`  |


<a id="android_package"></a>

## android_package

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/android:packaging.bzl", "android_package")

android_package(<a href="#android_package-name">name</a>, <a href="#android_package-apk">apk</a>)
</pre>

Exposes an APK as AppPackageInfo.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="android_package-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="android_package-apk"></a>apk |  android_binary (or any target producing a .apk).   | <a href="https://bazel.build/concepts/labels">Label</a> | required |  |


