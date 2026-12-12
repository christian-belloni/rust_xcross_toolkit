"""App Installer (.appinstaller) generation.

The App Installer file points at a hosted MSIX package so users can sideload or
auto-update it.
"""

load("//rust_xcross_toolkit/deploy:providers.bzl", "AppPackageInfo")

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
