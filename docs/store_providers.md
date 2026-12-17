<!-- Generated with Stardoc: http://skydoc.bazel.build -->

Providers for store uploads.

<a id="StoreUploadInfo"></a>

## StoreUploadInfo

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/store:providers.bzl", "StoreUploadInfo")

StoreUploadInfo(<a href="#StoreUploadInfo-artifact">artifact</a>, <a href="#StoreUploadInfo-plan">plan</a>, <a href="#StoreUploadInfo-store">store</a>)
</pre>

A validated store upload plan.

**FIELDS**

| Name  | Description |
| :------------- | :------------- |
| <a id="StoreUploadInfo-artifact"></a>artifact |  File: the package to upload    |
| <a id="StoreUploadInfo-plan"></a>plan |  File: the JSON upload plan    |
| <a id="StoreUploadInfo-store"></a>store |  str: play, appstore or windows    |


