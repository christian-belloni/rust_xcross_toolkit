<!-- Generated with Stardoc: http://skydoc.bazel.build -->

Providers for store uploads.

<a id="StoreCredentialsInfo"></a>

## StoreCredentialsInfo

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/store:providers.bzl", "StoreCredentialsInfo")

StoreCredentialsInfo(<a href="#StoreCredentialsInfo-env">env</a>, <a href="#StoreCredentialsInfo-files">files</a>, <a href="#StoreCredentialsInfo-store">store</a>, <a href="#StoreCredentialsInfo-values">values</a>)
</pre>

Credentials for a store publisher.

**FIELDS**

| Name  | Description |
| :------------- | :------------- |
| <a id="StoreCredentialsInfo-env"></a>env |  dict[str, str]: environment variable names for secret values by role    |
| <a id="StoreCredentialsInfo-files"></a>files |  dict[str, File]: credential files by role    |
| <a id="StoreCredentialsInfo-store"></a>store |  str: play, appstore or windows    |
| <a id="StoreCredentialsInfo-values"></a>values |  dict[str, str]: non-secret literal values by role (issuer_id, key_id, keychain_profile)    |


<a id="StoreUploadInfo"></a>

## StoreUploadInfo

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/store:providers.bzl", "StoreUploadInfo")

StoreUploadInfo(<a href="#StoreUploadInfo-artifact">artifact</a>, <a href="#StoreUploadInfo-plan">plan</a>, <a href="#StoreUploadInfo-store">store</a>)
</pre>

A validated store upload plan.

**FIELDS**

| Name  | Description |
| :------------- | :------------- |
| <a id="StoreUploadInfo-artifact"></a>artifact |  File: the package to upload    |
| <a id="StoreUploadInfo-plan"></a>plan |  File: the JSON upload plan    |
| <a id="StoreUploadInfo-store"></a>store |  str: play, appstore or windows    |


