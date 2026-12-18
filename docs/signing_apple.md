<!-- Generated with Stardoc: http://skydoc.bazel.build -->

macOS notarization.

Notarization is non-hermetic (network + Apple credentials), so the action is
marked no-cache/no-remote and targets are expected to be manual.

<a id="notarize"></a>

## notarize

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/signing:apple.bzl", "notarize")

notarize(<a href="#notarize-name">name</a>, <a href="#notarize-credentials">credentials</a>, <a href="#notarize-dry_run">dry_run</a>, <a href="#notarize-package">package</a>, <a href="#notarize-staple">staple</a>)
</pre>

Notarizes and (by default) staples a macOS package.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="notarize-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="notarize-credentials"></a>credentials |  App Store Connect credentials (appstore_credentials).   | <a href="https://bazel.build/concepts/labels">Label</a> | required |  |
| <a id="notarize-dry_run"></a>dry_run |  Copy the artifact without notarizing (tests without credentials).   | Boolean | optional |  `False`  |
| <a id="notarize-package"></a>package |  .pkg or .dmg to notarize.<br><br>Its dependency graph is built with `//rust_xcross_toolkit/signing:notarizing` set, so packaging and signing rules can prepare the artifact for notarization.   | <a href="https://bazel.build/concepts/labels">Label</a> | required |  |
| <a id="notarize-staple"></a>staple |  Staple and validate the notarization ticket.   | Boolean | optional |  `True`  |


<a id="sign_macos"></a>

## sign_macos

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/signing:apple.bzl", "sign_macos")

sign_macos(<a href="#sign_macos-name">name</a>, <a href="#sign_macos-entitlements">entitlements</a>, <a href="#sign_macos-package">package</a>, <a href="#sign_macos-signing">signing</a>)
</pre>

Signs a macOS artifact with the packaging toolchain's codesign wrapper.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="sign_macos-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="sign_macos-entitlements"></a>entitlements |  Optional entitlements plist to embed.   | <a href="https://bazel.build/concepts/labels">Label</a> | optional |  `None`  |
| <a id="sign_macos-package"></a>package |  Package to sign (pkg, dmg or app bundle).   | <a href="https://bazel.build/concepts/labels">Label</a> | required |  |
| <a id="sign_macos-signing"></a>signing |  Signing credentials.   | <a href="https://bazel.build/concepts/labels">Label</a> | required |  |


