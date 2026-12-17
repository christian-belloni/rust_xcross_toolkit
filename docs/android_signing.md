<!-- Generated with Stardoc: http://skydoc.bazel.build -->

Android signing configuration and rules.

<a id="android_signing_config"></a>

## android_signing_config

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/android:signing.bzl", "android_signing_config")

android_signing_config(<a href="#android_signing_config-name">name</a>, <a href="#android_signing_config-key_alias">key_alias</a>, <a href="#android_signing_config-key_password_env">key_password_env</a>, <a href="#android_signing_config-key_password_file">key_password_file</a>, <a href="#android_signing_config-key_password_path">key_password_path</a>,
                       <a href="#android_signing_config-keystore">keystore</a>, <a href="#android_signing_config-password_env">password_env</a>, <a href="#android_signing_config-password_file">password_file</a>, <a href="#android_signing_config-password_path">password_path</a>)
</pre>

Declares Android signing credentials.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="android_signing_config-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="android_signing_config-key_alias"></a>key_alias |  Key alias; the first key entry is used when empty.   | String | optional |  `""`  |
| <a id="android_signing_config-key_password_env"></a>key_password_env |  Environment variable for the key password; defaults to the store password.   | String | optional |  `""`  |
| <a id="android_signing_config-key_password_file"></a>key_password_file |  File containing the key password; overrides key_password_env.   | <a href="https://bazel.build/concepts/labels">Label</a> | optional |  `None`  |
| <a id="android_signing_config-key_password_path"></a>key_password_path |  Path to a key password file read at execution time (not an input).   | String | optional |  `""`  |
| <a id="android_signing_config-keystore"></a>keystore |  Keystore (PKCS#12 or JKS).   | <a href="https://bazel.build/concepts/labels">Label</a> | required |  |
| <a id="android_signing_config-password_env"></a>password_env |  Environment variable holding the keystore password. Pass it with --action_env.   | String | optional |  `"ANDROID_KEYSTORE_PASSWORD"`  |
| <a id="android_signing_config-password_file"></a>password_file |  File containing the keystore password; overrides password_env.   | <a href="https://bazel.build/concepts/labels">Label</a> | optional |  `None`  |
| <a id="android_signing_config-password_path"></a>password_path |  Path to a keystore password file read at execution time (not an input).   | String | optional |  `""`  |


<a id="sign_android"></a>

## sign_android

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/android:signing.bzl", "sign_android")

sign_android(<a href="#sign_android-name">name</a>, <a href="#sign_android-package">package</a>, <a href="#sign_android-signing">signing</a>)
</pre>

Signs an APK with apksigner or an AAB with the JDK JarSigner.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="sign_android-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="sign_android-package"></a>package |  Package to sign.   | <a href="https://bazel.build/concepts/labels">Label</a> | required |  |
| <a id="sign_android-signing"></a>signing |  Signing credentials.   | <a href="https://bazel.build/concepts/labels">Label</a> | required |  |


