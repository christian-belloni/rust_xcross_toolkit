<!-- Generated with Stardoc: http://skydoc.bazel.build -->

MSIX signing configuration and rules.

<a id="sign_msix"></a>

## sign_msix

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/windows:signing.bzl", "sign_msix")

sign_msix(<a href="#sign_msix-name">name</a>, <a href="#sign_msix-dry_run">dry_run</a>, <a href="#sign_msix-package">package</a>, <a href="#sign_msix-signing">signing</a>)
</pre>

Signs an MSIX package with the toolchain's signer.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="sign_msix-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="sign_msix-dry_run"></a>dry_run |  Copy the package instead of signing it (tests without signing tools).   | Boolean | optional |  `False`  |
| <a id="sign_msix-package"></a>package |  Package to sign.   | <a href="https://bazel.build/concepts/labels">Label</a> | required |  |
| <a id="sign_msix-signing"></a>signing |  Signing credentials.   | <a href="https://bazel.build/concepts/labels">Label</a> | required |  |


<a id="signing_config"></a>

## signing_config

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/windows:signing.bzl", "signing_config")

signing_config(<a href="#signing_config-name">name</a>, <a href="#signing_config-certificate">certificate</a>, <a href="#signing_config-identity">identity</a>, <a href="#signing_config-password_env">password_env</a>, <a href="#signing_config-timestamp_url">timestamp_url</a>)
</pre>

Declares MSIX signing credentials.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="signing_config-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="signing_config-certificate"></a>certificate |  PKCS#12 certificate used to sign the package.   | <a href="https://bazel.build/concepts/labels">Label</a> | required |  |
| <a id="signing_config-identity"></a>identity |  Certificate subject/identity for tooling that needs it.   | String | optional |  `""`  |
| <a id="signing_config-password_env"></a>password_env |  Environment variable holding the certificate password. Pass it to the action with --action_env.   | String | optional |  `"MSIX_CERT_PASSWORD"`  |
| <a id="signing_config-timestamp_url"></a>timestamp_url |  RFC3161 timestamp server. No default; leave empty to skip timestamping.   | String | optional |  `""`  |


