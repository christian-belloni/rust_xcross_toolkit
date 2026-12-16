<!-- Generated with Stardoc: http://skydoc.bazel.build -->

macOS packaging rules: `.pkg` installers and `.dmg` disk images.

They consume a `macos_application` directly; its archive is a `.zip` of the
signed `.app`. pkgbuild, productbuild and hdiutil are macOS only, so the
toolchain is exec-constrained to macOS.

<a id="macos_dmg"></a>

## macos_dmg

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/apple:macos.bzl", "macos_dmg")

macos_dmg(<a href="#macos_dmg-name">name</a>, <a href="#macos_dmg-application">application</a>, <a href="#macos_dmg-volume_name">volume_name</a>)
</pre>

Builds a macOS disk image (.dmg) from a macos_application.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="macos_dmg-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="macos_dmg-application"></a>application |  macos_application target.   | <a href="https://bazel.build/concepts/labels">Label</a> | required |  |
| <a id="macos_dmg-volume_name"></a>volume_name |  Disk image volume name.   | String | optional |  `"Install"`  |


<a id="macos_pkg"></a>

## macos_pkg

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/apple:macos.bzl", "macos_pkg")

macos_pkg(<a href="#macos_pkg-name">name</a>, <a href="#macos_pkg-application">application</a>, <a href="#macos_pkg-application_signing">application_signing</a>, <a href="#macos_pkg-identifier">identifier</a>, <a href="#macos_pkg-install_location">install_location</a>, <a href="#macos_pkg-signing">signing</a>, <a href="#macos_pkg-verify">verify</a>,
          <a href="#macos_pkg-version">version</a>)
</pre>

Builds a macOS installer package (.pkg) from a macos_application.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="macos_pkg-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="macos_pkg-application"></a>application |  macos_application target.   | <a href="https://bazel.build/concepts/labels">Label</a> | required |  |
| <a id="macos_pkg-application_signing"></a>application_signing |  Optional Developer ID Application credentials to re-sign the payload.   | <a href="https://bazel.build/concepts/labels">Label</a> | optional |  `None`  |
| <a id="macos_pkg-identifier"></a>identifier |  Installer package identifier; defaults to the app's bundle id.   | String | optional |  `""`  |
| <a id="macos_pkg-install_location"></a>install_location |  Installation directory.   | String | optional |  `"/Applications"`  |
| <a id="macos_pkg-signing"></a>signing |  Optional installer signing credentials (Developer ID Installer).   | <a href="https://bazel.build/concepts/labels">Label</a> | optional |  `None`  |
| <a id="macos_pkg-verify"></a>verify |  Codesign checks: none, signature, or notarization (Developer ID, timestamp, hardened runtime).   | String | optional |  `"signature"`  |
| <a id="macos_pkg-version"></a>version |  Installer package version; defaults to the app's version.   | String | optional |  `""`  |


