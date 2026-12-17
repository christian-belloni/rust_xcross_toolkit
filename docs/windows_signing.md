<!-- Generated with Stardoc: http://skydoc.bazel.build -->

MSIX signing rules.

<a id="sign_msix"></a>

## sign_msix

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/windows:signing.bzl", "sign_msix")

sign_msix(<a href="#sign_msix-name">name</a>, <a href="#sign_msix-package">package</a>, <a href="#sign_msix-signing">signing</a>)
</pre>

Signs an MSIX package with the toolchain's signer.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="sign_msix-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="sign_msix-package"></a>package |  Package to sign.   | <a href="https://bazel.build/concepts/labels">Label</a> | required |  |
| <a id="sign_msix-signing"></a>signing |  Signing credentials.   | <a href="https://bazel.build/concepts/labels">Label</a> | required |  |


