<!-- Generated with Stardoc: http://skydoc.bazel.build -->

Apple signing material assembled from conventional secret names.

Paths are relative to the root of a secret repository:

```
apple/developer-id-application.p12     apple/developer-id-application.password
apple/developer-id-installer.p12       apple/developer-id-installer.password
apple/asc-key.p8
apple/profiles/<team-id>/<bundle-id>/app-store.mobileprovision
apple/profiles/<team-id>/<bundle-id>/development.mobileprovision
apple/profiles/<team-id>/<bundle-id>/ad-hoc.mobileprovision
```

`apple_signing` scans a target's files for those paths and returns every
provider it can build. Consumers require the provider they need, so they never
name the application or the secret files.

<a id="apple_profile"></a>

## apple_profile

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/secret_store:apple.bzl", "apple_profile")

apple_profile(<a href="#apple_profile-name">name</a>, <a href="#apple_profile-kind">kind</a>, <a href="#apple_profile-match_certificates">match_certificates</a>, <a href="#apple_profile-min_days">min_days</a>, <a href="#apple_profile-signing">signing</a>)
</pre>

Exposes one provisioning profile as a file (e.g. for rules_apple), validated for expiry, bundle id and team. The "metadata" output group has the expiry/bundle/team/certificate JSON.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="apple_profile-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="apple_profile-kind"></a>kind |  Profile kind to expose.   | String | optional |  `"app-store"`  |
| <a id="apple_profile-match_certificates"></a>match_certificates |  Require the profile to contain the application signing certificate.   | Boolean | optional |  `False`  |
| <a id="apple_profile-min_days"></a>min_days |  Fail when the profile expires sooner than this many days.   | Integer | optional |  `0`  |
| <a id="apple_profile-signing"></a>signing |  An apple_signing target.   | <a href="https://bazel.build/concepts/labels">Label</a> | required |  |


<a id="apple_profile_setup"></a>

## apple_profile_setup

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/secret_store:apple.bzl", "apple_profile_setup")

apple_profile_setup(<a href="#apple_profile_setup-name">name</a>, <a href="#apple_profile_setup-bundle_id">bundle_id</a>, <a href="#apple_profile_setup-kind">kind</a>, <a href="#apple_profile_setup-secretctl">secretctl</a>, <a href="#apple_profile_setup-team">team</a>, <a href="#apple_profile_setup-team_id">team_id</a>)
</pre>

An executable (`bazel run`) that ensures a provisioning profile is in the secret store, prompting to create, download or import it. Reads the identity, credentials and passphrase from SECRETCTL_KEY_PATH, SECRETCTL_CREDENTIALS and SECRETCTL_PASSWORD (or SECRETCTL_PASSWORD_PATH).

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="apple_profile_setup-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="apple_profile_setup-bundle_id"></a>bundle_id |  Application bundle id.   | String | required |  |
| <a id="apple_profile_setup-kind"></a>kind |  Profile kind to ensure.   | String | optional |  `"app-store"`  |
| <a id="apple_profile_setup-secretctl"></a>secretctl |  The secretctl executable.   | <a href="https://bazel.build/concepts/labels">Label</a> | optional |  `"@rust_xcross_toolkit//tools/secretctl"`  |
| <a id="apple_profile_setup-team"></a>team |  Team on the secret server.   | String | required |  |
| <a id="apple_profile_setup-team_id"></a>team_id |  Apple team id.   | String | required |  |


<a id="apple_signing"></a>

## apple_signing

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/secret_store:apple.bzl", "apple_signing")

apple_signing(<a href="#apple_signing-name">name</a>, <a href="#apple_signing-asc_issuer_id">asc_issuer_id</a>, <a href="#apple_signing-asc_key_id">asc_key_id</a>, <a href="#apple_signing-bundle_id">bundle_id</a>, <a href="#apple_signing-require">require</a>, <a href="#apple_signing-secrets">secrets</a>, <a href="#apple_signing-team_id">team_id</a>)
</pre>

Assembles Apple signing material from conventional secret names.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="apple_signing-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="apple_signing-asc_issuer_id"></a>asc_issuer_id |  App Store Connect issuer id (not a secret).   | String | optional |  `""`  |
| <a id="apple_signing-asc_key_id"></a>asc_key_id |  App Store Connect key id (not a secret).   | String | optional |  `""`  |
| <a id="apple_signing-bundle_id"></a>bundle_id |  Application bundle id.   | String | required |  |
| <a id="apple_signing-require"></a>require |  Material that must be present: application, installer, asc-key, app-store, development, ad-hoc, mac-app-store, mac-development or mac-direct.   | List of strings | optional |  `[]`  |
| <a id="apple_signing-secrets"></a>secrets |  Target whose files follow the secret conventions, e.g. the generated repository's :secrets filegroup.   | <a href="https://bazel.build/concepts/labels">Label</a> | required |  |
| <a id="apple_signing-team_id"></a>team_id |  Apple team id.   | String | required |  |


<a id="apple_signing_config"></a>

## apple_signing_config

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/secret_store:apple.bzl", "apple_signing_config")

apple_signing_config(<a href="#apple_signing_config-name">name</a>, <a href="#apple_signing_config-identity">identity</a>, <a href="#apple_signing_config-password_env">password_env</a>, <a href="#apple_signing_config-role">role</a>, <a href="#apple_signing_config-signing">signing</a>, <a href="#apple_signing_config-timestamp_url">timestamp_url</a>)
</pre>

Turns extracted Apple signing material into AppleSigningInfo and SigningInfo.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="apple_signing_config-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="apple_signing_config-identity"></a>identity |  Deprecated: no longer used by Apple codesigning (rcodesign uses the certificate).   | String | optional |  `""`  |
| <a id="apple_signing_config-password_env"></a>password_env |  Environment variable holding the certificate password, when there is no password file.   | String | optional |  `"SIGNING_CERT_PASSWORD"`  |
| <a id="apple_signing_config-role"></a>role |  Certificate to expose.   | String | optional |  `"application"`  |
| <a id="apple_signing_config-signing"></a>signing |  An apple_signing target.   | <a href="https://bazel.build/concepts/labels">Label</a> | required |  |
| <a id="apple_signing_config-timestamp_url"></a>timestamp_url |  RFC3161 timestamp server, where supported. No default.   | String | optional |  `""`  |


<a id="appstore_credentials_from_signing"></a>

## appstore_credentials_from_signing

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/secret_store:apple.bzl", "appstore_credentials_from_signing")

appstore_credentials_from_signing(<a href="#appstore_credentials_from_signing-name">name</a>, <a href="#appstore_credentials_from_signing-signing">signing</a>)
</pre>

Builds App Store Connect credentials from extracted signing material.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="appstore_credentials_from_signing-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="appstore_credentials_from_signing-signing"></a>signing |  An apple_signing target with an App Store Connect key.   | <a href="https://bazel.build/concepts/labels">Label</a> | required |  |


