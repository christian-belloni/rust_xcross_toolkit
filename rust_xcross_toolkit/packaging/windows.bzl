"""Windows packaging.

MSIX packages, MSIX bundles, App Installer files and signing. The packaging
executables come from the msix toolchain; unsigned archives are structurally
valid but need a signature to install.
"""

load("//rust_xcross_toolkit/packaging:providers.bzl", "AppPackageInfo")
load("//toolchains:packaging_toolchain.bzl", "MSIX_TOOLCHAIN_TYPE")

# --- MSIX packages -----------------------------------------------------------

_REQUIRED_ASSETS = ["StoreLogo.png"]
_VISUAL_ASSETS = ["Square150x150Logo.png", "Square44x44Logo.png"]

_CONTENT_TYPES = {
    "dll": "application/octet-stream",
    "exe": "application/octet-stream",
    "json": "application/json",
    "png": "image/png",
    "xml": "application/xml",
}

MsixDependencyInfo = provider(
    doc = "A framework package dependency.",
    fields = {
        "min_version": "Minimum package version.",
        "name": "Package name.",
        "publisher": "Package publisher.",
    },
)

MsixTargetDeviceInfo = provider(
    doc = "A target device family.",
    fields = {
        "max_version_tested": "Highest Windows version tested.",
        "min_version": "Minimum Windows version.",
        "name": "Device family name.",
    },
)

def _xml_escape(value):
    return (
        value
            .replace("&", "&amp;")
            .replace("<", "&lt;")
            .replace(">", "&gt;")
            .replace("\"", "&quot;")
    )

def _extension(path):
    parts = path.split(".")
    return parts[-1].lower() if len(parts) > 1 else ""

def _msix_dependency_impl(ctx):
    return [MsixDependencyInfo(
        min_version = ctx.attr.min_version,
        name = ctx.attr.package_name,
        publisher = ctx.attr.publisher,
    )]

msix_dependency = rule(
    implementation = _msix_dependency_impl,
    attrs = {
        "min_version": attr.string(
            doc = "Minimum required version.",
            mandatory = True,
        ),
        "package_name": attr.string(
            doc = "Framework package name, e.g. Microsoft.VCLibs.140.00.",
            mandatory = True,
        ),
        "publisher": attr.string(
            doc = "Framework package publisher.",
            mandatory = True,
        ),
    },
    doc = "Declares a framework package dependency for msix_bundle.",
)

def _msix_target_device_impl(ctx):
    return [MsixTargetDeviceInfo(
        max_version_tested = ctx.attr.max_version_tested,
        min_version = ctx.attr.min_version,
        name = ctx.attr.device_family,
    )]

msix_target_device = rule(
    implementation = _msix_target_device_impl,
    attrs = {
        "device_family": attr.string(
            default = "Windows.Desktop",
            doc = "Device family name.",
        ),
        "max_version_tested": attr.string(
            default = "10.0.22621.0",
            doc = "Highest Windows version tested.",
        ),
        "min_version": attr.string(
            default = "10.0.17763.0",
            doc = "Minimum Windows version.",
        ),
    },
    doc = "Declares a target device family for msix_bundle.",
)

def _manifest(ctx, executable):
    display = _xml_escape(ctx.attr.display_name or ctx.label.name)
    description = _xml_escape(ctx.attr.description)

    lines = [
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>",
        "<Package",
        "    xmlns=\"http://schemas.microsoft.com/appx/manifest/foundation/windows10\"",
        "    xmlns:uap=\"http://schemas.microsoft.com/appx/manifest/uap/windows10\"",
        "    xmlns:rescap=\"http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities\"",
        "    IgnorableNamespaces=\"uap rescap\">",
        "  <Identity Name=\"{}\" Publisher=\"{}\" Version=\"{}\" ProcessorArchitecture=\"{}\" />".format(
            _xml_escape(ctx.attr.identity_name),
            _xml_escape(ctx.attr.publisher),
            ctx.attr.version,
            ctx.attr.architecture,
        ),
        "  <Properties>",
        "    <DisplayName>{}</DisplayName>".format(display),
        "    <PublisherDisplayName>{}</PublisherDisplayName>".format(_xml_escape(ctx.attr.publisher_display_name)),
        "    <Logo>Assets\\StoreLogo.png</Logo>",
        "    <Description>{}</Description>".format(description),
        "  </Properties>",
    ]

    if ctx.attr.framework:
        lines.append("  <Framework>true</Framework>")
    if ctx.attr.resource_package:
        lines.append("  <ResourcePackage>true</ResourcePackage>")

    if ctx.attr.resources_languages:
        lines.append("  <Resources>")
        for language in ctx.attr.resources_languages:
            lines.append("    <Resource Language=\"{}\" />".format(_xml_escape(language)))
        lines.append("  </Resources>")

    lines.append("  <Dependencies>")
    if ctx.attr.target_device_families:
        for target in ctx.attr.target_device_families:
            info = target[MsixTargetDeviceInfo]
            lines.append(
                "    <TargetDeviceFamily Name=\"{}\" MinVersion=\"{}\" MaxVersionTested=\"{}\" />".format(
                    _xml_escape(info.name),
                    info.min_version,
                    info.max_version_tested,
                ),
            )
    else:
        lines.append("    <TargetDeviceFamily Name=\"Windows.Desktop\" MinVersion=\"10.0.17763.0\" MaxVersionTested=\"10.0.22621.0\" />")
    for target in ctx.attr.package_dependencies:
        info = target[MsixDependencyInfo]
        lines.append(
            "    <PackageDependency Name=\"{}\" Publisher=\"{}\" MinVersion=\"{}\" />".format(
                _xml_escape(info.name),
                _xml_escape(info.publisher),
                info.min_version,
            ),
        )
    lines.append("  </Dependencies>")

    capabilities = []
    if ctx.attr.run_full_trust:
        capabilities.append("    <rescap:Capability Name=\"runFullTrust\" />")
    for capability in ctx.attr.capabilities:
        capabilities.append("    <Capability Name=\"{}\" />".format(_xml_escape(capability)))
    for capability in ctx.attr.restricted_capabilities:
        capabilities.append("    <rescap:Capability Name=\"{}\" />".format(_xml_escape(capability)))
    if capabilities:
        lines.append("  <Capabilities>")
        lines.extend(capabilities)
        lines.append("  </Capabilities>")

    if ctx.attr.package_extensions:
        lines.append("  <Extensions>")
        lines.append(ctx.attr.package_extensions)
        lines.append("  </Extensions>")

    if executable:
        visual_attrs = [
            "DisplayName=\"{}\"".format(display),
            "Description=\"{}\"".format(description),
            "BackgroundColor=\"{}\"".format(_xml_escape(ctx.attr.background_color)),
            "Square150x150Logo=\"Assets\\Square150x150Logo.png\"",
            "Square44x44Logo=\"Assets\\Square44x44Logo.png\"",
        ]
        if ctx.attr.app_list_entry:
            visual_attrs.append("AppListEntry=\"{}\"".format(ctx.attr.app_list_entry))

        lines.extend([
            "  <Applications>",
            "    <Application Id=\"App\" Executable=\"{}\" EntryPoint=\"{}\">".format(
                _xml_escape(executable),
                _xml_escape(ctx.attr.entry_point),
            ),
            "      <uap:VisualElements " + "\n          ".join(visual_attrs) + ">",
        ])
        if ctx.attr.default_tile_wide_logo:
            lines.append("        <uap:DefaultTile Wide310x150Logo=\"Assets\\{}\" />".format(
                _xml_escape(ctx.attr.default_tile_wide_logo),
            ))
        if ctx.attr.splash_screen_image:
            lines.append("        <uap:SplashScreen Image=\"Assets\\{}\" />".format(
                _xml_escape(ctx.attr.splash_screen_image),
            ))
        lines.append("      </uap:VisualElements>")

        if ctx.attr.application_extensions:
            lines.append("      <Extensions>")
            lines.append(ctx.attr.application_extensions)
            lines.append("      </Extensions>")

        lines.extend([
            "    </Application>",
            "  </Applications>",
        ])

    lines.append("</Package>")

    return "\n".join(lines) + "\n"

def _content_types(entries):
    types = {"xml": "application/xml"}
    for dest in entries:
        extension = _extension(dest)
        if extension:
            types[extension] = _CONTENT_TYPES.get(extension, "application/octet-stream")

    lines = [
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>",
        "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">",
    ]
    for extension in sorted(types):
        lines.append("  <Default Extension=\"{}\" ContentType=\"{}\" />".format(extension, types[extension]))
    lines.append("  <Override PartName=\"/AppxManifest.xml\" ContentType=\"application/vnd.ms-appx.manifest+xml\" />")
    lines.append("</Types>")
    return "\n".join(lines) + "\n"

def _collect(target, destination, entries, files):
    outputs = target[DefaultInfo].files.to_list()
    for output in outputs:
        dest = destination if len(outputs) == 1 else destination.rstrip("/") + "/" + output.basename
        entries.append(dest)
        files.append((output, dest))

def _msix_bundle_impl(ctx):
    entries = []
    files = []

    for target, destination in ctx.attr.payload.items():
        _collect(target, destination, entries, files)

    asset_names = []
    for target in ctx.attr.assets:
        asset_files = target[DefaultInfo].files.to_list()
        for asset in asset_files:
            entries.append("Assets/" + asset.basename)
            files.append((asset, "Assets/" + asset.basename))
            asset_names.append(asset.basename)

    required = list(_REQUIRED_ASSETS)
    if ctx.attr.executable:
        required.extend(_VISUAL_ASSETS)
    for asset in required:
        if asset not in asset_names:
            fail("msix_bundle '%s': missing required asset %s in `assets`" % (ctx.label.name, asset))

    if ctx.attr.executable and ctx.attr.executable not in entries:
        fail("msix_bundle '%s': executable '%s' is not among the packaged files %s" % (
            ctx.label.name,
            ctx.attr.executable,
            entries,
        ))

    manifest = ctx.actions.declare_file(ctx.label.name + "/AppxManifest.xml")
    ctx.actions.write(manifest, _manifest(ctx, ctx.attr.executable))

    content_types = ctx.actions.declare_file(ctx.label.name + "/[Content_Types].xml")
    ctx.actions.write(content_types, _content_types(entries))

    out = ctx.actions.declare_file(ctx.label.name + ".msix")

    args = ctx.actions.args()
    args.add("--out", out)
    args.add("--manifest", manifest)
    args.add("--content-types", content_types)
    for (file, dest) in files:
        args.add("--file", "%s=%s" % (file.path, dest))

    ctx.actions.run(
        inputs = depset([manifest, content_types] + [file for (file, _) in files]),
        executable = ctx.toolchains[MSIX_TOOLCHAIN_TYPE].pack,
        arguments = [args],
        outputs = [out],
        mnemonic = "MsixPack",
        progress_message = "Packaging MSIX for %{label}",
    )

    return [
        DefaultInfo(files = depset([out])),
        AppPackageInfo(
            artifact = out,
            metadata = {
                "architecture": ctx.attr.architecture,
                "artifact_kind": "msix",
                "identity": ctx.attr.identity_name,
                "publisher": ctx.attr.publisher,
                "version": ctx.attr.version,
            },
            platform = "windows",
        ),
    ]

msix_bundle = rule(
    implementation = _msix_bundle_impl,
    attrs = {
        "app_list_entry": attr.string(
            doc = "AppListEntry attribute: default or none.",
            values = ["", "default", "none"],
        ),
        "application_extensions": attr.string(
            doc = "Raw XML inserted in the Application <Extensions> element.",
        ),
        "architecture": attr.string(
            default = "x64",
            doc = "MSIX processor architecture.",
            values = ["x64", "x86", "arm64", "arm", "neutral"],
        ),
        "assets": attr.label_list(
            allow_files = True,
            doc = "Images placed under Assets/. Must include " + ", ".join(_REQUIRED_ASSETS + _VISUAL_ASSETS) + " for application packages.",
        ),
        "background_color": attr.string(
            default = "transparent",
            doc = "Tile background color.",
        ),
        "capabilities": attr.string_list(
            doc = "Capability names emitted as <Capability>.",
        ),
        "default_tile_wide_logo": attr.string(
            doc = "Wide tile image (in Assets/) for uap:DefaultTile.",
        ),
        "description": attr.string(
            doc = "Package description.",
        ),
        "display_name": attr.string(
            doc = "Display name; defaults to the target name.",
        ),
        "entry_point": attr.string(
            default = "Windows.FullTrustApplication",
            doc = "Application EntryPoint.",
        ),
        "executable": attr.string(
            doc = "Entry point inside the package, matching a payload destination. Omit for framework/resource packages.",
        ),
        "framework": attr.bool(
            default = False,
            doc = "Whether this is a framework package.",
        ),
        "identity_name": attr.string(
            doc = "Package identity name, e.g. com.example.app.",
            mandatory = True,
        ),
        "package_dependencies": attr.label_list(
            doc = "Framework packages this package depends on.",
            providers = [MsixDependencyInfo],
        ),
        "package_extensions": attr.string(
            doc = "Raw XML inserted in the package <Extensions> element.",
        ),
        "payload": attr.label_keyed_string_dict(
            allow_files = True,
            doc = "Files to package, mapped to their path inside the MSIX.",
            mandatory = True,
        ),
        "publisher": attr.string(
            default = "CN=Example",
            doc = "Publisher identity (must match the signing certificate).",
        ),
        "publisher_display_name": attr.string(
            default = "Example",
            doc = "Publisher display name.",
        ),
        "resource_package": attr.bool(
            default = False,
            doc = "Whether this is a resource package.",
        ),
        "resources_languages": attr.string_list(
            doc = "Languages declared in the <Resources> element.",
        ),
        "restricted_capabilities": attr.string_list(
            doc = "Restricted capability names emitted as <rescap:Capability>.",
        ),
        "run_full_trust": attr.bool(
            default = True,
            doc = "Whether to declare the runFullTrust restricted capability.",
        ),
        "splash_screen_image": attr.string(
            doc = "Splash screen image (in Assets/) for uap:SplashScreen.",
        ),
        "target_device_families": attr.label_list(
            doc = "Target device families; defaults to Windows.Desktop.",
            providers = [MsixTargetDeviceInfo],
        ),
        "version": attr.string(
            default = "1.0.0.0",
            doc = "Four-part MSIX version.",
        ),
    },
    doc = "Packages an application into an unsigned MSIX archive.",
    toolchains = [MSIX_TOOLCHAIN_TYPE],
)

# --- MSIX bundles ------------------------------------------------------------

def _msixbundle_impl(ctx):
    packages = [dep[AppPackageInfo] for dep in ctx.attr.packages]
    if not packages:
        fail("msixbundle '%s' needs at least one package" % ctx.label.name)

    first = packages[0].metadata
    for package in packages[1:]:
        for field in ["identity", "publisher", "version"]:
            if package.metadata[field] != first[field]:
                fail("msixbundle '%s': packages must share %s (%s != %s)" % (
                    ctx.label.name,
                    field,
                    package.metadata[field],
                    first[field],
                ))

    out = ctx.actions.declare_file(ctx.label.name + ".msixbundle")

    args = ctx.actions.args()
    args.add("--out", out)
    args.add("--identity", first["identity"])
    args.add("--publisher", first["publisher"])
    args.add("--version", first["version"])
    for package in packages:
        args.add("--package", "%s|%s|%s" % (
            package.artifact.path,
            package.metadata["architecture"],
            package.metadata["version"],
        ))

    ctx.actions.run(
        inputs = depset([package.artifact for package in packages]),
        executable = ctx.toolchains[MSIX_TOOLCHAIN_TYPE].bundle_pack,
        arguments = [args],
        outputs = [out],
        mnemonic = "MsixBundlePack",
        progress_message = "Packaging MSIX bundle for %{label}",
    )

    return [
        DefaultInfo(files = depset([out])),
        AppPackageInfo(
            artifact = out,
            metadata = {
                "architecture": "neutral",
                "artifact_kind": "msixbundle",
                "identity": first["identity"],
                "publisher": first["publisher"],
                "version": first["version"],
            },
            platform = "windows",
        ),
    ]

msixbundle = rule(
    implementation = _msixbundle_impl,
    attrs = {
        "packages": attr.label_list(
            doc = "MSIX packages (same identity, publisher and version).",
            mandatory = True,
            providers = [AppPackageInfo],
        ),
    },
    doc = "Groups architecture-specific MSIX packages into an unsigned MSIX bundle.",
    toolchains = [MSIX_TOOLCHAIN_TYPE],
)

# --- App Installer -----------------------------------------------------------

def _escape(value):
    return (
        value
            .replace("&", "&amp;")
            .replace("<", "&lt;")
            .replace(">", "&gt;")
            .replace("\"", "&quot;")
    )

def _appinstaller_impl(ctx):
    package = ctx.attr.package[AppPackageInfo]
    metadata = package.metadata

    attributes = "Version=\"1.0\""
    if ctx.attr.uri:
        attributes += " Uri=\"{}\"".format(_escape(ctx.attr.uri))

    lines = [
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>",
        "<AppInstaller {} xmlns=\"http://schemas.microsoft.com/appx/appinstaller/2018\">".format(attributes),
        "  <MainPackage Name=\"{}\" Version=\"{}\" Publisher=\"{}\" ProcessorArchitecture=\"{}\" Uri=\"{}\" />".format(
            _escape(metadata["identity"]),
            metadata["version"],
            _escape(metadata["publisher"]),
            metadata["architecture"],
            _escape(ctx.attr.package_uri),
        ),
    ]
    if ctx.attr.update_on_launch:
        lines.extend([
            "  <UpdateSettings>",
            "    <OnLaunch HoursBetweenUpdateChecks=\"{}\" />".format(ctx.attr.hours_between_update_checks),
            "  </UpdateSettings>",
        ])
    lines.append("</AppInstaller>")

    out = ctx.actions.declare_file(ctx.label.name + ".appinstaller")
    ctx.actions.write(out, "\n".join(lines) + "\n")

    return [
        DefaultInfo(files = depset([out])),
        AppPackageInfo(
            artifact = out,
            metadata = metadata,
            platform = "windows",
        ),
    ]

appinstaller = rule(
    implementation = _appinstaller_impl,
    attrs = {
        "hours_between_update_checks": attr.int(
            default = 0,
            doc = "Hours between update checks when OnLaunch is enabled.",
        ),
        "package": attr.label(
            doc = "Package to install.",
            mandatory = True,
            providers = [AppPackageInfo],
        ),
        "package_uri": attr.string(
            doc = "URL where the package is hosted.",
            mandatory = True,
        ),
        "update_on_launch": attr.bool(
            default = True,
            doc = "Whether to check for updates when the app launches.",
        ),
        "uri": attr.string(
            doc = "URL of the .appinstaller file itself.",
        ),
    },
    doc = "Generates an App Installer file for a package.",
)

