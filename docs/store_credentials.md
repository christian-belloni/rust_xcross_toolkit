<!-- Generated with Stardoc: http://skydoc.bazel.build -->

Store credential declarations.

`store_credentials` is the low-level rule; the per-store macros set the store
and the canonical credential roles for you.

<a id="store_credentials"></a>

## store_credentials

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/store:credentials.bzl", "store_credentials")

store_credentials(<a href="#store_credentials-name">name</a>, <a href="#store_credentials-env">env</a>, <a href="#store_credentials-files">files</a>, <a href="#store_credentials-store">store</a>, <a href="#store_credentials-values">values</a>)
</pre>

Declares store credentials without committing secrets.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="store_credentials-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="store_credentials-env"></a>env |  Secret environment variable names by role (values are never stored).   | <a href="https://bazel.build/rules/lib/core/dict">Dictionary: String -> String</a> | optional |  `{}`  |
| <a id="store_credentials-files"></a>files |  Credential files mapped to their role.   | <a href="https://bazel.build/rules/lib/core/dict">Dictionary: Label -> String</a> | optional |  `{}`  |
| <a id="store_credentials-store"></a>store |  Store the credentials belong to.   | String | required |  |
| <a id="store_credentials-values"></a>values |  Non-secret credential values by role (e.g. issuer_id, key_id, keychain_profile).   | <a href="https://bazel.build/rules/lib/core/dict">Dictionary: String -> String</a> | optional |  `{}`  |


<a id="appstore_credentials"></a>

## appstore_credentials

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/store:credentials.bzl", "appstore_credentials")

appstore_credentials(<a href="#appstore_credentials-name">name</a>, <a href="#appstore_credentials-api_key">api_key</a>, <a href="#appstore_credentials-key_id">key_id</a>, <a href="#appstore_credentials-issuer_id">issuer_id</a>, <a href="#appstore_credentials-keychain_profile">keychain_profile</a>, <a href="#appstore_credentials-kwargs">**kwargs</a>)
</pre>

Declares App Store Connect credentials.

Used by both `appstore_upload` and `notarize`.


**PARAMETERS**


| Name  | Description | Default Value |
| :------------- | :------------- | :------------- |
| <a id="appstore_credentials-name"></a>name |  Target name.   |  none |
| <a id="appstore_credentials-api_key"></a>api_key |  The App Store Connect API key (`.p8` file).   |  `None` |
| <a id="appstore_credentials-key_id"></a>key_id |  API key ID.   |  `None` |
| <a id="appstore_credentials-issuer_id"></a>issuer_id |  API issuer ID; omit for individual API keys.   |  `None` |
| <a id="appstore_credentials-keychain_profile"></a>keychain_profile |  notarytool keychain profile, created with `notarytool store-credentials` (alternative to the key).   |  `None` |
| <a id="appstore_credentials-kwargs"></a>kwargs |  Forwarded to `store_credentials` (e.g. tags, visibility).   |  none |


<a id="microsoft_store_credentials"></a>

## microsoft_store_credentials

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/store:credentials.bzl", "microsoft_store_credentials")

microsoft_store_credentials(<a href="#microsoft_store_credentials-name">name</a>, <a href="#microsoft_store_credentials-azure">azure</a>, <a href="#microsoft_store_credentials-kwargs">**kwargs</a>)
</pre>

Declares Microsoft Store credentials from an Entra application JSON file.

The JSON file holds `tenant_id`, `client_id` and `client_secret`.


**PARAMETERS**


| Name  | Description | Default Value |
| :------------- | :------------- | :------------- |
| <a id="microsoft_store_credentials-name"></a>name |  Target name.   |  none |
| <a id="microsoft_store_credentials-azure"></a>azure |  The Entra application credentials JSON file.   |  none |
| <a id="microsoft_store_credentials-kwargs"></a>kwargs |  Forwarded to `store_credentials` (e.g. tags, visibility).   |  none |


<a id="play_credentials"></a>

## play_credentials

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/store:credentials.bzl", "play_credentials")

play_credentials(<a href="#play_credentials-name">name</a>, <a href="#play_credentials-service_account">service_account</a>, <a href="#play_credentials-kwargs">**kwargs</a>)
</pre>

Declares Google Play credentials from a service account JSON key.

**PARAMETERS**


| Name  | Description | Default Value |
| :------------- | :------------- | :------------- |
| <a id="play_credentials-name"></a>name |  Target name.   |  none |
| <a id="play_credentials-service_account"></a>service_account |  The service account JSON key file.   |  none |
| <a id="play_credentials-kwargs"></a>kwargs |  Forwarded to `store_credentials` (e.g. tags, visibility).   |  none |


