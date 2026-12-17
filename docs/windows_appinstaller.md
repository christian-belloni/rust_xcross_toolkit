<!-- Generated with Stardoc: http://skydoc.bazel.build -->

App Installer (.appinstaller) generation.

The App Installer file points at a hosted MSIX package so users can sideload or
auto-update it.

<a id="appinstaller"></a>

## appinstaller

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/windows:appinstaller.bzl", "appinstaller")

appinstaller(<a href="#appinstaller-name">name</a>, <a href="#appinstaller-hours_between_update_checks">hours_between_update_checks</a>, <a href="#appinstaller-package">package</a>, <a href="#appinstaller-package_uri">package_uri</a>, <a href="#appinstaller-update_on_launch">update_on_launch</a>, <a href="#appinstaller-uri">uri</a>)
</pre>

Generates an App Installer file for a package.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="appinstaller-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="appinstaller-hours_between_update_checks"></a>hours_between_update_checks |  Hours between update checks when OnLaunch is enabled.   | Integer | optional |  `0`  |
| <a id="appinstaller-package"></a>package |  Package to install.   | <a href="https://bazel.build/concepts/labels">Label</a> | required |  |
| <a id="appinstaller-package_uri"></a>package_uri |  URL where the package is hosted.   | String | required |  |
| <a id="appinstaller-update_on_launch"></a>update_on_launch |  Whether to check for updates when the app launches.   | Boolean | optional |  `True`  |
| <a id="appinstaller-uri"></a>uri |  URL of the .appinstaller file itself.   | String | optional |  `""`  |


