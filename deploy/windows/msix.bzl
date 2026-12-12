"""MSIX packaging.

Assembles an unsigned MSIX archive from a payload and generated metadata. The
archive is structurally valid but not installable until it is signed (which also
adds the block map and signature parts).
"""

load("//deploy:providers.bzl", "AppPackageInfo")

_REQUIRED_ASSETS = [
    "Square150x150Logo.png",
    "Square44x44Logo.png",
    "StoreLogo.png",
]

_CONTENT_TYPES = {
    "dll": "application/octet-stream",
    "exe": "application/octet-stream",
    "json": "application/json",
    "png": "image/png",
    "xml": "application/xml",
}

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

def _manifest(ctx, executable):
    capabilities = []
    if ctx.attr.run_full_trust:
        capabilities.append('    <rescap:Capability Name="runFullTrust" />')
    for capability in ctx.attr.capabilities:
        capabilities.append('    <Capability Name="{}" />'.format(_xml_escape(capability)))
    for capability in ctx.attr.restricted_capabilities:
        capabilities.append('    <rescap:Capability Name="{}" />'.format(_xml_escape(capability)))

    capabilities_xml = ""
    if capabilities:
        capabilities_xml = "  <Capabilities>\n" + "\n".join(capabilities) + "\n  </Capabilities>\n"

    return """<?xml version="1.0" encoding="utf-8"?>
<Package
    xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10"
    xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10"
    xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities"
    IgnorableNamespaces="uap rescap">
  <Identity Name="{identity}" Publisher="{publisher}" Version="{version}" ProcessorArchitecture="{arch}" />
  <Properties>
    <DisplayName>{display}</DisplayName>
    <PublisherDisplayName>{publisher_display}</PublisherDisplayName>
    <Logo>Assets\\StoreLogo.png</Logo>
    <Description>{description}</Description>
  </Properties>
  <Dependencies>
    <TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.17763.0" MaxVersionTested="10.0.22621.0" />
  </Dependencies>
{capabilities}  <Applications>
    <Application Id="App" Executable="{executable}" EntryPoint="{entry_point}">
      <uap:VisualElements DisplayName="{display}" Description="{description}" BackgroundColor="transparent"
          Square150x150Logo="Assets\\Square150x150Logo.png" Square44x44Logo="Assets\\Square44x44Logo.png" />
    </Application>
  </Applications>
</Package>
""".format(
        arch = ctx.attr.architecture,
        capabilities = capabilities_xml,
        description = _xml_escape(ctx.attr.description),
        display = _xml_escape(ctx.attr.display_name or ctx.label.name),
        entry_point = _xml_escape(ctx.attr.entry_point),
        executable = _xml_escape(executable),
        identity = _xml_escape(ctx.attr.identity_name),
        publisher = _xml_escape(ctx.attr.publisher),
        publisher_display = _xml_escape(ctx.attr.publisher_display_name),
        version = ctx.attr.version,
    )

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

    for required in _REQUIRED_ASSETS:
        if required not in asset_names:
            fail("msix_bundle '%s': missing required asset %s in `assets`" % (ctx.label.name, required))

    if ctx.attr.executable not in entries:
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
        executable = ctx.attr._msix_pack[DefaultInfo].files_to_run,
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
                "identity": ctx.attr.identity_name,
                "version": ctx.attr.version,
            },
            platform = "windows",
        ),
    ]

msix_bundle = rule(
    implementation = _msix_bundle_impl,
    attrs = {
        "architecture": attr.string(
            default = "x64",
            doc = "MSIX processor architecture.",
            values = ["x64", "x86", "arm64", "arm", "neutral"],
        ),
        "assets": attr.label_list(
            allow_files = True,
            doc = "Images placed under Assets/. Must include " + ", ".join(_REQUIRED_ASSETS) + ".",
        ),
        "capabilities": attr.string_list(
            doc = "Capability names emitted as <Capability>.",
        ),
        "description": attr.string(
            doc = "Package description.",
        ),
        "entry_point": attr.string(
            default = "Windows.FullTrustApplication",
            doc = "Application EntryPoint.",
        ),
        "display_name": attr.string(
            doc = "Display name; defaults to the target name.",
        ),
        "executable": attr.string(
            doc = "Entry point inside the package, matching a payload destination.",
            mandatory = True,
        ),
        "identity_name": attr.string(
            doc = "Package identity name, e.g. com.example.app.",
            mandatory = True,
        ),
        "payload": attr.label_keyed_string_dict(
            allow_files = True,
            doc = "Files to package, mapped to their path inside the MSIX.",
            mandatory = True,
        ),
        "publisher": attr.string(
            default = "CN=Example",
            doc = "Publisher identity (must match the signing certificate later).",
        ),
        "publisher_display_name": attr.string(
            default = "Example",
            doc = "Publisher display name.",
        ),
        "restricted_capabilities": attr.string_list(
            doc = "Restricted capability names emitted as <rescap:Capability>.",
        ),
        "run_full_trust": attr.bool(
            default = True,
            doc = "Whether to declare the runFullTrust restricted capability.",
        ),
        "version": attr.string(
            default = "1.0.0.0",
            doc = "Four-part MSIX version.",
        ),
        "_msix_pack": attr.label(
            cfg = "exec",
            default = Label("//tools/msix_pack:msix_pack"),
            executable = True,
        ),
    },
    doc = "Packages an application into an unsigned MSIX archive.",
)
