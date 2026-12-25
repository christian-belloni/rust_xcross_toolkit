"""Repository rule and module extension for prebuilt Rust tool binaries.

Every Rust tool is published as `{tool}-{version}-{triple}.tar.gz` on the
toolkit's GitHub releases. The extension creates one repository per tool,
exposing the binary as the executable `//:{tool}` (runnable with `bazel run`,
e.g. `bazel run @secretctl_toolchain//:secretctl -- list --team my_team`);
toolchain declarations reference it.

Usage in the root MODULE.bazel:

```starlark
prebuilt = use_extension("@rust_xcross_toolkit//toolchains:prebuilt_binaries.bzl", "prebuilt_binaries")
prebuilt.tool(name = "pkg_pack_toolchain", tool = "pkg_pack")
use_repo(prebuilt, "pkg_pack_toolchain")
```
"""

_DEFAULT_URL_TEMPLATE = "https://github.com/christian-belloni/rust_xcross_toolkit/releases/download/v{version}/{tool}-{version}-{triple}.tar.gz"

# Platforms with published tool binaries; each gets its own constrained
# toolchain so remote execution never runs a binary for another platform.
SUPPORTED_TRIPLES = [
    "aarch64-apple-darwin",
    "aarch64-unknown-linux-gnu",
    "x86_64-apple-darwin",
    "x86_64-pc-windows-gnullvm",
    "x86_64-unknown-linux-gnu",
]

def platform_repo_name(name, triple):
    return name + "_" + triple.replace("-", "_").replace(".", "_")

def _host_triple(rctx):
    os_name = rctx.os.name.lower()
    arch = rctx.os.arch.lower()

    if "mac" in os_name or "darwin" in os_name:
        os_part = "apple-darwin"
    elif "linux" in os_name:
        os_part = "unknown-linux-gnu"
    elif "windows" in os_name:
        os_part = "pc-windows-gnullvm"
    else:
        fail("Unsupported host OS for prebuilt binaries: %s" % os_name)

    if arch in ["aarch64", "arm64"]:
        cpu = "aarch64"
    elif arch in ["x86_64", "amd64"]:
        cpu = "x86_64"
    else:
        fail("Unsupported host architecture for prebuilt binaries: %s" % arch)

    return cpu + "-" + os_part

def _prebuilt_binary_repository_impl(rctx):
    tool = rctx.attr.tool
    triple = rctx.attr.triple or _host_triple(rctx)

    url = rctx.attr.urls.get(triple)
    if not url:
        if not rctx.attr.version:
            fail("Either `urls` or `version` must be set for prebuilt_binaries.tool()")
        template = rctx.attr.url_template or _DEFAULT_URL_TEMPLATE
        url = template.format(version = rctx.attr.version, triple = triple, tool = tool)
    sha256 = rctx.attr.sha256s.get(triple, "")

    rctx.download_and_extract(url = url, sha256 = sha256)

    windows = "windows" in triple
    binary = tool + (".exe" if windows else "")
    if not rctx.path(binary).exists:
        fail("No %s found in the downloaded archive" % binary)

    # A subdirectory keeps the file name free to equal the filegroup target.
    stable = "bin/" + binary
    result = rctx.execute(["mkdir", "-p", "bin"])
    if result.return_code != 0:
        fail("Failed to create the bin directory: %s" % result.stderr)
    if windows:
        result = rctx.execute(["cmd", "/c", "copy", binary, stable.replace("/", "\\")])
        if result.return_code != 0:
            fail("Failed to copy the %s binary: %s" % (tool, result.stderr))
    else:
        rctx.symlink(binary, stable)

        # Extracted archives lose the executable bit on some platforms.
        result = rctx.execute(["chmod", "+x", stable])
        if result.return_code != 0:
            fail("Failed to chmod the %s binary: %s" % (tool, result.stderr))

    rctx.file("BUILD.bazel", """
load("@rust_xcross_toolkit//toolchains:prebuilt_binaries.bzl", "prebuilt_executable")

prebuilt_executable(
    name = "{tool}",
    binary = "{stable}",
    visibility = ["//visibility:public"],
)
""".format(tool = tool, stable = stable))

def _prebuilt_executable_impl(ctx):
    binary = ctx.file.binary

    # DefaultInfo.executable must be created by the rule: link the prebuilt
    # binary as the output executable.
    ctx.actions.symlink(
        output = ctx.outputs.executable,
        target_file = binary,
        is_executable = True,
    )
    return [DefaultInfo(
        executable = ctx.outputs.executable,
        files = depset([binary]),
        runfiles = ctx.runfiles(files = [binary]),
    )]

prebuilt_executable = rule(
    implementation = _prebuilt_executable_impl,
    attrs = {
        "binary": attr.label(
            allow_single_file = True,
            mandatory = True,
            doc = "The prebuilt binary to run.",
        ),
    },
    doc = "Runs a prebuilt binary with `bazel run`, e.g. `bazel run @secretctl_toolchain//:secretctl -- list --team my_team`.",
    executable = True,
)

prebuilt_binary_repository = repository_rule(
    implementation = _prebuilt_binary_repository_impl,
    attrs = {
        "sha256s": attr.string_dict(
            doc = "Optional SHA-256 of the archive, keyed by host triple.",
        ),
        "tool": attr.string(
            doc = "Binary name, e.g. pkg_pack.",
            mandatory = True,
        ),
        "triple": attr.string(
            doc = "Override the detected host triple (for testing).",
        ),
        "url_template": attr.string(
            doc = "URL template with {version}, {triple} and {tool} placeholders.",
        ),
        "urls": attr.string_dict(
            doc = "Optional archive URL, keyed by host triple.",
        ),
        "version": attr.string(
            doc = "Toolkit release version, e.g. 0.7.2.",
        ),
    },
    doc = "Downloads a prebuilt Rust tool binary for the host platform.",
)

_tool_tag = tag_class(
    attrs = {
        "name": attr.string(
            doc = "Repository name to generate.",
            mandatory = True,
        ),
        "tool": attr.string(
            doc = "Binary name, e.g. pkg_pack.",
            mandatory = True,
        ),
        "sha256s": attr.string_dict(
            doc = "Optional SHA-256 of the archive, keyed by host triple.",
        ),
        "triple": attr.string(
            doc = "Override the detected host triple (for testing).",
        ),
        "url_template": attr.string(
            doc = "URL template with {version}, {triple} and {tool} placeholders.",
        ),
        "urls": attr.string_dict(
            doc = "Optional archive URL, keyed by host triple.",
        ),
        "version": attr.string(
            doc = "Toolkit release version; defaults to the declaring module's version.",
        ),
    },
    doc = "Downloads a prebuilt Rust tool binary for the host.",
)

def _prebuilt_binaries_extension_impl(mctx):
    for module in mctx.modules:
        for tag in module.tags.tool:
            version = tag.version or module.version
            prebuilt_binary_repository(
                name = tag.name,
                tool = tag.tool,
                sha256s = tag.sha256s,
                triple = tag.triple,
                url_template = tag.url_template,
                urls = tag.urls,
                version = version,
            )
            if tag.triple:
                continue
            for triple in SUPPORTED_TRIPLES:
                prebuilt_binary_repository(
                    name = platform_repo_name(tag.name, triple),
                    tool = tag.tool,
                    sha256s = tag.sha256s,
                    triple = triple,
                    url_template = tag.url_template,
                    urls = tag.urls,
                    version = version,
                )

prebuilt_binaries = module_extension(
    implementation = _prebuilt_binaries_extension_impl,
    tag_classes = {"tool": _tool_tag},
    doc = "Provides prebuilt Rust tool binaries for the host platform.",
)
