<!-- Generated with Stardoc: http://skydoc.bazel.build -->

Android signing material assembled from conventional secret names.

Paths are relative to the root of a secret repository:

```
android/keystore.jks            android/keystore.password
android/key.password
android/play-service-account.json
```

The keystore is team-scoped: one keystore can sign many applications. The key
alias is the one non-file input, so it is a required attribute.

<a id="android_signing"></a>

## android_signing

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/secret_store:android.bzl", "android_signing")

android_signing(<a href="#android_signing-name">name</a>, <a href="#android_signing-key_alias">key_alias</a>, <a href="#android_signing-secrets">secrets</a>)
</pre>

Assembles Android signing material from conventional secret names.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="android_signing-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="android_signing-key_alias"></a>key_alias |  Key alias inside the keystore.   | String | required |  |
| <a id="android_signing-secrets"></a>secrets |  Target whose files follow the secret conventions, e.g. the generated repository's :secrets filegroup.   | <a href="https://bazel.build/concepts/labels">Label</a> | required |  |


<a id="android_signing_config_from_secrets"></a>

## android_signing_config_from_secrets

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/secret_store:android.bzl", "android_signing_config_from_secrets")

android_signing_config_from_secrets(<a href="#android_signing_config_from_secrets-name">name</a>, <a href="#android_signing_config_from_secrets-key_password_env">key_password_env</a>, <a href="#android_signing_config_from_secrets-password_env">password_env</a>, <a href="#android_signing_config_from_secrets-signing">signing</a>, <a href="#android_signing_config_from_secrets-validate">validate</a>)
</pre>

Turns extracted Android signing material into SigningInfo.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="android_signing_config_from_secrets-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="android_signing_config_from_secrets-key_password_env"></a>key_password_env |  Environment variable for the key password, when there is no key password file.   | String | optional |  `""`  |
| <a id="android_signing_config_from_secrets-password_env"></a>password_env |  Environment variable for the keystore password, when there is no password file.   | String | optional |  `""`  |
| <a id="android_signing_config_from_secrets-signing"></a>signing |  An android_signing target.   | <a href="https://bazel.build/concepts/labels">Label</a> | required |  |
| <a id="android_signing_config_from_secrets-validate"></a>validate |  Check that the passwords open the keystore and the alias exists.   | Boolean | optional |  `True`  |


<a id="play_credentials_from_signing"></a>

## play_credentials_from_signing

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/secret_store:android.bzl", "play_credentials_from_signing")

play_credentials_from_signing(<a href="#play_credentials_from_signing-name">name</a>, <a href="#play_credentials_from_signing-signing">signing</a>)
</pre>

Builds Google Play credentials from extracted signing material.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="play_credentials_from_signing-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="play_credentials_from_signing-signing"></a>signing |  An android_signing target with a Play service account.   | <a href="https://bazel.build/concepts/labels">Label</a> | required |  |


