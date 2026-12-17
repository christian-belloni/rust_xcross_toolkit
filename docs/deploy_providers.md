<!-- Generated with Stardoc: http://skydoc.bazel.build -->

Providers shared by the deployment rules.

<a id="AppMetadataInfo"></a>

## AppMetadataInfo

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy:providers.bzl", "AppMetadataInfo")

AppMetadataInfo(<a href="#AppMetadataInfo-entitlements">entitlements</a>, <a href="#AppMetadataInfo-identity">identity</a>, <a href="#AppMetadataInfo-manifest">manifest</a>)
</pre>

Analysis-time application metadata forwarded by packaging rules.

**FIELDS**

| Name  | Description |
| :------------- | :------------- |
| <a id="AppMetadataInfo-entitlements"></a>entitlements |  File or None: entitlements used for signing.    |
| <a id="AppMetadataInfo-identity"></a>identity |  str: bundle or package identity.    |
| <a id="AppMetadataInfo-manifest"></a>manifest |  File or None: merged Android manifest.    |


<a id="AppPackageInfo"></a>

## AppPackageInfo

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy:providers.bzl", "AppPackageInfo")

AppPackageInfo(<a href="#AppPackageInfo-artifact">artifact</a>, <a href="#AppPackageInfo-metadata">metadata</a>, <a href="#AppPackageInfo-platform">platform</a>)
</pre>

A packaged application artifact.

**FIELDS**

| Name  | Description |
| :------------- | :------------- |
| <a id="AppPackageInfo-artifact"></a>artifact |  File: the packaged archive.    |
| <a id="AppPackageInfo-metadata"></a>metadata |  dict: package metadata (version, identity, ...).    |
| <a id="AppPackageInfo-platform"></a>platform |  str: android, ios, macos or windows.    |


<a id="SigningInfo"></a>

## SigningInfo

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy:providers.bzl", "SigningInfo")

SigningInfo(<a href="#SigningInfo-certificate">certificate</a>, <a href="#SigningInfo-extra">extra</a>, <a href="#SigningInfo-identity">identity</a>, <a href="#SigningInfo-password_env">password_env</a>, <a href="#SigningInfo-password_path">password_path</a>, <a href="#SigningInfo-platform">platform</a>, <a href="#SigningInfo-timestamp_url">timestamp_url</a>)
</pre>

Signing credentials and parameters.

**FIELDS**

| Name  | Description |
| :------------- | :------------- |
| <a id="SigningInfo-certificate"></a>certificate |  File: the signing certificate.    |
| <a id="SigningInfo-extra"></a>extra |  dict: platform-specific parameters.    |
| <a id="SigningInfo-identity"></a>identity |  str: certificate subject or signing identity.    |
| <a id="SigningInfo-password_env"></a>password_env |  str: environment variable holding the certificate password.    |
| <a id="SigningInfo-password_path"></a>password_path |  str: path to a password file read at execution time (not an input).    |
| <a id="SigningInfo-platform"></a>platform |  str: windows, android or apple.    |
| <a id="SigningInfo-timestamp_url"></a>timestamp_url |  str: RFC3161 timestamp server, or empty.    |


<a id="StoreCredentialsInfo"></a>

## StoreCredentialsInfo

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy:providers.bzl", "StoreCredentialsInfo")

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


