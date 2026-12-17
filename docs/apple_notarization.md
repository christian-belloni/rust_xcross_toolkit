<!-- Generated with Stardoc: http://skydoc.bazel.build -->

macOS notarization.

Notarization is non-hermetic (network + Apple credentials), so the action is
marked no-cache/no-remote and targets are expected to be manual.

<a id="notarize"></a>

## notarize

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/apple:notarization.bzl", "notarize")

notarize(<a href="#notarize-name">name</a>, <a href="#notarize-credentials">credentials</a>, <a href="#notarize-dry_run">dry_run</a>, <a href="#notarize-package">package</a>, <a href="#notarize-staple">staple</a>)
</pre>

Notarizes and (by default) staples a macOS package.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="notarize-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="notarize-credentials"></a>credentials |  Notarization credentials.   | <a href="https://bazel.build/concepts/labels">Label</a> | required |  |
| <a id="notarize-dry_run"></a>dry_run |  Copy the artifact without notarizing (tests without credentials).   | Boolean | optional |  `False`  |
| <a id="notarize-package"></a>package |  .pkg or .dmg to notarize.   | <a href="https://bazel.build/concepts/labels">Label</a> | required |  |
| <a id="notarize-staple"></a>staple |  Staple and validate the notarization ticket.   | Boolean | optional |  `True`  |


<a id="notary_credentials"></a>

## notary_credentials

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/apple:notarization.bzl", "notary_credentials")

notary_credentials(<a href="#notary_credentials-name">name</a>, <a href="#notary_credentials-api_key">api_key</a>, <a href="#notary_credentials-issuer_id">issuer_id</a>, <a href="#notary_credentials-key_id">key_id</a>, <a href="#notary_credentials-keychain_profile">keychain_profile</a>)
</pre>

Declares App Store Connect credentials for notarization.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="notary_credentials-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="notary_credentials-api_key"></a>api_key |  App Store Connect API key (.p8).   | <a href="https://bazel.build/concepts/labels">Label</a> | optional |  `None`  |
| <a id="notary_credentials-issuer_id"></a>issuer_id |  API issuer id; leave empty for individual API keys.   | String | optional |  `""`  |
| <a id="notary_credentials-key_id"></a>key_id |  API key id.   | String | optional |  `""`  |
| <a id="notary_credentials-keychain_profile"></a>keychain_profile |  notarytool keychain profile, created with 'notarytool store-credentials'.   | String | optional |  `""`  |


<a id="NotaryCredentialsInfo"></a>

## NotaryCredentialsInfo

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/apple:notarization.bzl", "NotaryCredentialsInfo")

NotaryCredentialsInfo(<a href="#NotaryCredentialsInfo-api_key">api_key</a>, <a href="#NotaryCredentialsInfo-issuer_id">issuer_id</a>, <a href="#NotaryCredentialsInfo-key_id">key_id</a>, <a href="#NotaryCredentialsInfo-keychain_profile">keychain_profile</a>)
</pre>

App Store Connect credentials used for notarization.

**FIELDS**

| Name  | Description |
| :------------- | :------------- |
| <a id="NotaryCredentialsInfo-api_key"></a>api_key |  File or None: the .p8 private key    |
| <a id="NotaryCredentialsInfo-issuer_id"></a>issuer_id |  str: API issuer id (empty for individual keys)    |
| <a id="NotaryCredentialsInfo-key_id"></a>key_id |  str: API key id    |
| <a id="NotaryCredentialsInfo-keychain_profile"></a>keychain_profile |  str: notarytool keychain profile (alternative to the key)    |


