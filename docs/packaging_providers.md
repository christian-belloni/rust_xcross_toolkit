<!-- Generated with Stardoc: http://skydoc.bazel.build -->

Providers for packaging rules.

<a id="AppMetadataInfo"></a>

## AppMetadataInfo

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/packaging:providers.bzl", "AppMetadataInfo")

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
load("@rust_xcross_toolkit//rust_xcross_toolkit/packaging:providers.bzl", "AppPackageInfo")

AppPackageInfo(<a href="#AppPackageInfo-artifact">artifact</a>, <a href="#AppPackageInfo-metadata">metadata</a>, <a href="#AppPackageInfo-platform">platform</a>)
</pre>

A packaged application artifact.

**FIELDS**

| Name  | Description |
| :------------- | :------------- |
| <a id="AppPackageInfo-artifact"></a>artifact |  File: the packaged archive.    |
| <a id="AppPackageInfo-metadata"></a>metadata |  dict: package metadata (version, identity, ...).    |
| <a id="AppPackageInfo-platform"></a>platform |  str: android, ios, macos or windows.    |


