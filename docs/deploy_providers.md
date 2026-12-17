<!-- Generated with Stardoc: http://skydoc.bazel.build -->

Providers shared by the deployment rules.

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


