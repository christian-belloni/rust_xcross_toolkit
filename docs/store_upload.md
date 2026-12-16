<!-- Generated with Stardoc: http://skydoc.bazel.build -->

Store upload planning.

The `store_upload` rule produces a hermetic, diffable JSON plan for an
artifact. Publishing is a separate, non-hermetic step.

<a id="store_credentials"></a>

## store_credentials

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/store:upload.bzl", "store_credentials")

store_credentials(<a href="#store_credentials-name">name</a>, <a href="#store_credentials-env">env</a>, <a href="#store_credentials-files">files</a>, <a href="#store_credentials-store">store</a>)
</pre>

Declares store credentials without committing secrets.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="store_credentials-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="store_credentials-env"></a>env |  Secret environment variable names by role (values are never stored).   | <a href="https://bazel.build/rules/lib/core/dict">Dictionary: String -> String</a> | optional |  `{}`  |
| <a id="store_credentials-files"></a>files |  Credential files mapped to their role.   | <a href="https://bazel.build/rules/lib/core/dict">Dictionary: Label -> String</a> | optional |  `{}`  |
| <a id="store_credentials-store"></a>store |  Store the credentials belong to.   | String | required |  |


<a id="store_upload"></a>

## store_upload

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/store:upload.bzl", "store_upload")

store_upload(<a href="#store_upload-name">name</a>, <a href="#store_upload-artifact">artifact</a>, <a href="#store_upload-credentials">credentials</a>, <a href="#store_upload-settings">settings</a>, <a href="#store_upload-store">store</a>)
</pre>

Validates an artifact and produces a hermetic JSON upload plan.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="store_upload-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="store_upload-artifact"></a>artifact |  Package to upload.   | <a href="https://bazel.build/concepts/labels">Label</a> | required |  |
| <a id="store_upload-credentials"></a>credentials |  Store credentials.   | <a href="https://bazel.build/concepts/labels">Label</a> | required |  |
| <a id="store_upload-settings"></a>settings |  Store-specific settings (e.g. package_name, track).   | <a href="https://bazel.build/rules/lib/core/dict">Dictionary: String -> String</a> | optional |  `{}`  |
| <a id="store_upload-store"></a>store |  Target store.   | String | required |  |


<a id="appstore_upload"></a>

## appstore_upload

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/store:upload.bzl", "appstore_upload")

appstore_upload(<a href="#appstore_upload-name">name</a>, <a href="#appstore_upload-artifact">artifact</a>, <a href="#appstore_upload-credentials">credentials</a>, <a href="#appstore_upload-bundle_id">bundle_id</a>, <a href="#appstore_upload-kwargs">**kwargs</a>)
</pre>

Uploads an IPA or PKG to the App Store.

**PARAMETERS**


| Name  | Description | Default Value |
| :------------- | :------------- | :------------- |
| <a id="appstore_upload-name"></a>name |  Target name.   |  none |
| <a id="appstore_upload-artifact"></a>artifact |  Package to upload.   |  none |
| <a id="appstore_upload-credentials"></a>credentials |  Store credentials.   |  none |
| <a id="appstore_upload-bundle_id"></a>bundle_id |  Application bundle id; derived from the artifact when omitted.   |  `None` |
| <a id="appstore_upload-kwargs"></a>kwargs |  Allowed common attributes (tags, visibility, ...).   |  none |


<a id="microsoft_store_upload"></a>

## microsoft_store_upload

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/store:upload.bzl", "microsoft_store_upload")

microsoft_store_upload(<a href="#microsoft_store_upload-name">name</a>, <a href="#microsoft_store_upload-artifact">artifact</a>, <a href="#microsoft_store_upload-credentials">credentials</a>, <a href="#microsoft_store_upload-identity">identity</a>, <a href="#microsoft_store_upload-application_id">application_id</a>, <a href="#microsoft_store_upload-kwargs">**kwargs</a>)
</pre>

Uploads an MSIX to the Microsoft Store.

**PARAMETERS**


| Name  | Description | Default Value |
| :------------- | :------------- | :------------- |
| <a id="microsoft_store_upload-name"></a>name |  Target name.   |  none |
| <a id="microsoft_store_upload-artifact"></a>artifact |  Package to upload.   |  none |
| <a id="microsoft_store_upload-credentials"></a>credentials |  Store credentials.   |  none |
| <a id="microsoft_store_upload-identity"></a>identity |  Package identity name.   |  none |
| <a id="microsoft_store_upload-application_id"></a>application_id |  Microsoft Store application id.   |  none |
| <a id="microsoft_store_upload-kwargs"></a>kwargs |  Allowed common attributes (tags, visibility, ...).   |  none |


<a id="play_upload"></a>

## play_upload

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/store:upload.bzl", "play_upload")

play_upload(<a href="#play_upload-name">name</a>, <a href="#play_upload-artifact">artifact</a>, <a href="#play_upload-credentials">credentials</a>, <a href="#play_upload-package_name">package_name</a>, <a href="#play_upload-track">track</a>, <a href="#play_upload-kwargs">**kwargs</a>)
</pre>

Uploads an APK/AAB to the Play Store.

**PARAMETERS**


| Name  | Description | Default Value |
| :------------- | :------------- | :------------- |
| <a id="play_upload-name"></a>name |  Target name.   |  none |
| <a id="play_upload-artifact"></a>artifact |  Package to upload.   |  none |
| <a id="play_upload-credentials"></a>credentials |  Store credentials.   |  none |
| <a id="play_upload-package_name"></a>package_name |  Play application id; derived from the artifact when omitted.   |  `None` |
| <a id="play_upload-track"></a>track |  Release track.   |  `"internal"` |
| <a id="play_upload-kwargs"></a>kwargs |  Allowed common attributes (tags, visibility, ...).   |  none |


