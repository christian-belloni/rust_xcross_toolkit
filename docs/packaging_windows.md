<!-- Generated with Stardoc: http://skydoc.bazel.build -->

Windows packaging.

MSIX packages, MSIX bundles, App Installer files and signing. The packaging
executables come from the msix toolchain; unsigned archives are structurally
valid but need a signature to install.

<a id="appinstaller"></a>

## appinstaller

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/packaging:windows.bzl", "appinstaller")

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


<a id="msix_bundle"></a>

## msix_bundle

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/packaging:windows.bzl", "msix_bundle")

msix_bundle(<a href="#msix_bundle-name">name</a>, <a href="#msix_bundle-app_list_entry">app_list_entry</a>, <a href="#msix_bundle-application_extensions">application_extensions</a>, <a href="#msix_bundle-architecture">architecture</a>, <a href="#msix_bundle-assets">assets</a>, <a href="#msix_bundle-background_color">background_color</a>,
            <a href="#msix_bundle-capabilities">capabilities</a>, <a href="#msix_bundle-default_tile_wide_logo">default_tile_wide_logo</a>, <a href="#msix_bundle-description">description</a>, <a href="#msix_bundle-display_name">display_name</a>, <a href="#msix_bundle-entry_point">entry_point</a>, <a href="#msix_bundle-executable">executable</a>,
            <a href="#msix_bundle-framework">framework</a>, <a href="#msix_bundle-identity_name">identity_name</a>, <a href="#msix_bundle-package_dependencies">package_dependencies</a>, <a href="#msix_bundle-package_extensions">package_extensions</a>, <a href="#msix_bundle-payload">payload</a>, <a href="#msix_bundle-publisher">publisher</a>,
            <a href="#msix_bundle-publisher_display_name">publisher_display_name</a>, <a href="#msix_bundle-resource_package">resource_package</a>, <a href="#msix_bundle-resources_languages">resources_languages</a>, <a href="#msix_bundle-restricted_capabilities">restricted_capabilities</a>,
            <a href="#msix_bundle-run_full_trust">run_full_trust</a>, <a href="#msix_bundle-splash_screen_image">splash_screen_image</a>, <a href="#msix_bundle-target_device_families">target_device_families</a>, <a href="#msix_bundle-version">version</a>)
</pre>

Packages an application into an unsigned MSIX archive.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="msix_bundle-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="msix_bundle-app_list_entry"></a>app_list_entry |  AppListEntry attribute: default or none.   | String | optional |  `""`  |
| <a id="msix_bundle-application_extensions"></a>application_extensions |  Raw XML inserted in the Application <Extensions> element.   | String | optional |  `""`  |
| <a id="msix_bundle-architecture"></a>architecture |  MSIX processor architecture.   | String | optional |  `"x64"`  |
| <a id="msix_bundle-assets"></a>assets |  Images placed under Assets/. Must include StoreLogo.png, Square150x150Logo.png, Square44x44Logo.png for application packages.   | <a href="https://bazel.build/concepts/labels">List of labels</a> | optional |  `[]`  |
| <a id="msix_bundle-background_color"></a>background_color |  Tile background color.   | String | optional |  `"transparent"`  |
| <a id="msix_bundle-capabilities"></a>capabilities |  Capability names emitted as <Capability>.   | List of strings | optional |  `[]`  |
| <a id="msix_bundle-default_tile_wide_logo"></a>default_tile_wide_logo |  Wide tile image (in Assets/) for uap:DefaultTile.   | String | optional |  `""`  |
| <a id="msix_bundle-description"></a>description |  Package description.   | String | optional |  `""`  |
| <a id="msix_bundle-display_name"></a>display_name |  Display name; defaults to the target name.   | String | optional |  `""`  |
| <a id="msix_bundle-entry_point"></a>entry_point |  Application EntryPoint.   | String | optional |  `"Windows.FullTrustApplication"`  |
| <a id="msix_bundle-executable"></a>executable |  Entry point inside the package, matching a payload destination. Omit for framework/resource packages.   | String | optional |  `""`  |
| <a id="msix_bundle-framework"></a>framework |  Whether this is a framework package.   | Boolean | optional |  `False`  |
| <a id="msix_bundle-identity_name"></a>identity_name |  Package identity name, e.g. com.example.app.   | String | required |  |
| <a id="msix_bundle-package_dependencies"></a>package_dependencies |  Framework packages this package depends on.   | <a href="https://bazel.build/concepts/labels">List of labels</a> | optional |  `[]`  |
| <a id="msix_bundle-package_extensions"></a>package_extensions |  Raw XML inserted in the package <Extensions> element.   | String | optional |  `""`  |
| <a id="msix_bundle-payload"></a>payload |  Files to package, mapped to their path inside the MSIX.   | <a href="https://bazel.build/rules/lib/core/dict">Dictionary: Label -> String</a> | required |  |
| <a id="msix_bundle-publisher"></a>publisher |  Publisher identity (must match the signing certificate).   | String | optional |  `"CN=Example"`  |
| <a id="msix_bundle-publisher_display_name"></a>publisher_display_name |  Publisher display name.   | String | optional |  `"Example"`  |
| <a id="msix_bundle-resource_package"></a>resource_package |  Whether this is a resource package.   | Boolean | optional |  `False`  |
| <a id="msix_bundle-resources_languages"></a>resources_languages |  Languages declared in the <Resources> element.   | List of strings | optional |  `[]`  |
| <a id="msix_bundle-restricted_capabilities"></a>restricted_capabilities |  Restricted capability names emitted as <rescap:Capability>.   | List of strings | optional |  `[]`  |
| <a id="msix_bundle-run_full_trust"></a>run_full_trust |  Whether to declare the runFullTrust restricted capability.   | Boolean | optional |  `True`  |
| <a id="msix_bundle-splash_screen_image"></a>splash_screen_image |  Splash screen image (in Assets/) for uap:SplashScreen.   | String | optional |  `""`  |
| <a id="msix_bundle-target_device_families"></a>target_device_families |  Target device families; defaults to Windows.Desktop.   | <a href="https://bazel.build/concepts/labels">List of labels</a> | optional |  `[]`  |
| <a id="msix_bundle-version"></a>version |  Four-part MSIX version.   | String | optional |  `"1.0.0.0"`  |


<a id="msix_dependency"></a>

## msix_dependency

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/packaging:windows.bzl", "msix_dependency")

msix_dependency(<a href="#msix_dependency-name">name</a>, <a href="#msix_dependency-min_version">min_version</a>, <a href="#msix_dependency-package_name">package_name</a>, <a href="#msix_dependency-publisher">publisher</a>)
</pre>

Declares a framework package dependency for msix_bundle.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="msix_dependency-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="msix_dependency-min_version"></a>min_version |  Minimum required version.   | String | required |  |
| <a id="msix_dependency-package_name"></a>package_name |  Framework package name, e.g. Microsoft.VCLibs.140.00.   | String | required |  |
| <a id="msix_dependency-publisher"></a>publisher |  Framework package publisher.   | String | required |  |


<a id="msix_target_device"></a>

## msix_target_device

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/packaging:windows.bzl", "msix_target_device")

msix_target_device(<a href="#msix_target_device-name">name</a>, <a href="#msix_target_device-device_family">device_family</a>, <a href="#msix_target_device-max_version_tested">max_version_tested</a>, <a href="#msix_target_device-min_version">min_version</a>)
</pre>

Declares a target device family for msix_bundle.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="msix_target_device-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="msix_target_device-device_family"></a>device_family |  Device family name.   | String | optional |  `"Windows.Desktop"`  |
| <a id="msix_target_device-max_version_tested"></a>max_version_tested |  Highest Windows version tested.   | String | optional |  `"10.0.22621.0"`  |
| <a id="msix_target_device-min_version"></a>min_version |  Minimum Windows version.   | String | optional |  `"10.0.17763.0"`  |


<a id="msixbundle"></a>

## msixbundle

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/packaging:windows.bzl", "msixbundle")

msixbundle(<a href="#msixbundle-name">name</a>, <a href="#msixbundle-packages">packages</a>)
</pre>

Groups architecture-specific MSIX packages into an unsigned MSIX bundle.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="msixbundle-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="msixbundle-packages"></a>packages |  MSIX packages (same identity, publisher and version).   | <a href="https://bazel.build/concepts/labels">List of labels</a> | required |  |


<a id="MsixDependencyInfo"></a>

## MsixDependencyInfo

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/packaging:windows.bzl", "MsixDependencyInfo")

MsixDependencyInfo(<a href="#MsixDependencyInfo-min_version">min_version</a>, <a href="#MsixDependencyInfo-name">name</a>, <a href="#MsixDependencyInfo-publisher">publisher</a>)
</pre>

A framework package dependency.

**FIELDS**

| Name  | Description |
| :------------- | :------------- |
| <a id="MsixDependencyInfo-min_version"></a>min_version |  Minimum package version.    |
| <a id="MsixDependencyInfo-name"></a>name |  Package name.    |
| <a id="MsixDependencyInfo-publisher"></a>publisher |  Package publisher.    |


<a id="MsixTargetDeviceInfo"></a>

## MsixTargetDeviceInfo

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/packaging:windows.bzl", "MsixTargetDeviceInfo")

MsixTargetDeviceInfo(<a href="#MsixTargetDeviceInfo-max_version_tested">max_version_tested</a>, <a href="#MsixTargetDeviceInfo-min_version">min_version</a>, <a href="#MsixTargetDeviceInfo-name">name</a>)
</pre>

A target device family.

**FIELDS**

| Name  | Description |
| :------------- | :------------- |
| <a id="MsixTargetDeviceInfo-max_version_tested"></a>max_version_tested |  Highest Windows version tested.    |
| <a id="MsixTargetDeviceInfo-min_version"></a>min_version |  Minimum Windows version.    |
| <a id="MsixTargetDeviceInfo-name"></a>name |  Device family name.    |


