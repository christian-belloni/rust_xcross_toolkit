<!-- Generated with Stardoc: http://skydoc.bazel.build -->

Shared signing configuration.

<a id="signing_config"></a>

## signing_config

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/signing:config.bzl", "signing_config")

signing_config(<a href="#signing_config-name">name</a>, <a href="#signing_config-certificate">certificate</a>, <a href="#signing_config-identity">identity</a>, <a href="#signing_config-keychain">keychain</a>, <a href="#signing_config-password_env">password_env</a>, <a href="#signing_config-password_file">password_file</a>, <a href="#signing_config-password_path">password_path</a>,
               <a href="#signing_config-platform">platform</a>, <a href="#signing_config-timestamp_url">timestamp_url</a>)
</pre>

Declares signing credentials (certificate, identity and password source).

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="signing_config-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="signing_config-certificate"></a>certificate |  PKCS#12 certificate or platform key material. Omit to use the keychain.   | <a href="https://bazel.build/concepts/labels">Label</a> | optional |  `None`  |
| <a id="signing_config-identity"></a>identity |  Signing identity, e.g. the certificate subject common name.   | String | optional |  `""`  |
| <a id="signing_config-keychain"></a>keychain |  Keychain holding the identity; the default search list when empty.   | String | optional |  `""`  |
| <a id="signing_config-password_env"></a>password_env |  Environment variable holding the certificate password. Pass it with --action_env.   | String | optional |  `"SIGNING_CERT_PASSWORD"`  |
| <a id="signing_config-password_file"></a>password_file |  Password file passed as an action input (e.g. from the secret store); overrides password_path.   | <a href="https://bazel.build/concepts/labels">Label</a> | optional |  `None`  |
| <a id="signing_config-password_path"></a>password_path |  Path to a password file read at execution time; overrides the global flag.   | String | optional |  `""`  |
| <a id="signing_config-platform"></a>platform |  Target platform (informational).   | String | optional |  `"apple"`  |
| <a id="signing_config-timestamp_url"></a>timestamp_url |  RFC3161 timestamp server, where supported. No default.   | String | optional |  `""`  |


