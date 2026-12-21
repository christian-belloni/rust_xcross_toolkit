<!-- Generated with Stardoc: http://skydoc.bazel.build -->

Providers for signing rules.

<a id="SigningInfo"></a>

## SigningInfo

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/signing:providers.bzl", "SigningInfo")

SigningInfo(<a href="#SigningInfo-certificate">certificate</a>, <a href="#SigningInfo-extra">extra</a>, <a href="#SigningInfo-identity">identity</a>, <a href="#SigningInfo-password_env">password_env</a>, <a href="#SigningInfo-password_file">password_file</a>, <a href="#SigningInfo-password_path">password_path</a>, <a href="#SigningInfo-platform">platform</a>,
            <a href="#SigningInfo-timestamp_url">timestamp_url</a>)
</pre>

Signing credentials and parameters.

**FIELDS**

| Name  | Description |
| :------------- | :------------- |
| <a id="SigningInfo-certificate"></a>certificate |  File: the signing certificate.    |
| <a id="SigningInfo-extra"></a>extra |  dict: platform-specific parameters.    |
| <a id="SigningInfo-identity"></a>identity |  str: certificate subject or signing identity.    |
| <a id="SigningInfo-password_env"></a>password_env |  str: environment variable holding the certificate password.    |
| <a id="SigningInfo-password_file"></a>password_file |  File or None: password file passed as an action input (from password_file).    |
| <a id="SigningInfo-password_path"></a>password_path |  str: path to a password file read at execution time (an input when it comes from password_file).    |
| <a id="SigningInfo-platform"></a>platform |  str: windows, android or apple.    |
| <a id="SigningInfo-timestamp_url"></a>timestamp_url |  str: RFC3161 timestamp server, or empty.    |


<a id="signing_info_from_apple"></a>

## signing_info_from_apple

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/signing:providers.bzl", "signing_info_from_apple")

signing_info_from_apple(<a href="#signing_info_from_apple-apple">apple</a>)
</pre>

Converts an Apple codesigning provider into the generic signing provider.

**PARAMETERS**


| Name  | Description | Default Value |
| :------------- | :------------- | :------------- |
| <a id="signing_info_from_apple-apple"></a>apple |  an `AppleSigningInfo` value from `@rules_apple_codesign`.   |  none |

**RETURNS**

The equivalent `SigningInfo`.


