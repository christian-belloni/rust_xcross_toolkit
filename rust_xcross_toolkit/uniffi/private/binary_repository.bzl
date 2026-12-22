"""Repository rule for prebuilt uniffi-bindgen binaries."""
visibility(["//docs:__pkg__", "//rust_xcross_toolkit/uniffi:__pkg__"])

_DEFAULT_URL_TEMPLATE = "https://github.com/christian-belloni/rust_xcross_toolkit/releases/download/v{version}/uniffi-bindgen-{version}-{triple}.tar.gz"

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
        fail("Unsupported host OS for prebuilt uniffi-bindgen: %s" % os_name)

    if arch in ["aarch64", "arm64"]:
        cpu = "aarch64"
    elif arch in ["x86_64", "amd64"]:
        cpu = "x86_64"
    else:
        fail("Unsupported host architecture for prebuilt uniffi-bindgen: %s" % arch)

    return cpu + "-" + os_part

def _platform_constraints(triple):
    """The exec platform constraints of a prebuilt binary."""
    if triple.endswith("apple-darwin"):
        os_constraint = "@platforms//os:macos"
    elif "linux" in triple:
        os_constraint = "@platforms//os:linux"
    elif "windows" in triple:
        os_constraint = "@platforms//os:windows"
    else:
        fail("Unsupported triple for prebuilt uniffi-bindgen: %s" % triple)
    cpu_constraint = (
        "@platforms//cpu:aarch64" if triple.startswith("aarch64") else "@platforms//cpu:x86_64"
    )
    return [os_constraint, cpu_constraint]

def _uniffi_bindgen_binary_repository_impl(rctx):
    triple = rctx.attr.triple or _host_triple(rctx)

    url = rctx.attr.urls.get(triple)
    if not url:
        if not rctx.attr.version:
            fail("Either `urls` or `version` must be set for uniffi.toolchain()")
        template = rctx.attr.url_template or _DEFAULT_URL_TEMPLATE
        url = template.format(version = rctx.attr.version, triple = triple)
    sha256 = rctx.attr.sha256s.get(triple, "")

    rctx.download_and_extract(
        url = url,
        sha256 = sha256,
    )

    windows = "windows" in triple
    binary = "uniffi-bindgen.exe" if windows else "uniffi-bindgen"

    # Extracted archives lose the executable bit on some platforms.
    if not windows:
        result = rctx.execute(["chmod", "+x", binary])
        if result.return_code != 0:
            fail("Failed to chmod the uniffi-bindgen binary: %s" % result.stderr)

    rctx.file("BUILD.bazel", """
load("@rust_xcross_toolkit//toolchains:uniffi_toolchain.bzl", "declare_uniffi_toolchain")

filegroup(
    name = "bindgen",
    srcs = ["{binary}"],
    visibility = ["//visibility:public"],
)

declare_uniffi_toolchain(
    name = "default",
    exec_compatible_with = [{constraints}],
    uniffi_bindgen = ":bindgen",
    visibility = ["//visibility:public"],
)
""".format(
        binary = binary,
        constraints = ", ".join(["\"%s\"" % constraint for constraint in _platform_constraints(triple)]),
    ))

uniffi_bindgen_binary_repository = repository_rule(
    implementation = _uniffi_bindgen_binary_repository_impl,
    attrs = {
        "sha256s": attr.string_dict(
            doc = "Optional SHA-256 of the archive, keyed by host triple.",
        ),
        "triple": attr.string(
            doc = "Override the detected host triple (for testing).",
        ),
        "url_template": attr.string(
            doc = "URL template with {version} and {triple} placeholders.",
        ),
        "urls": attr.string_dict(
            doc = "Optional archive URL, keyed by host triple.",
        ),
        "version": attr.string(
            doc = "Toolkit release version, e.g. 0.2.0.",
        ),
    },
    doc = "Downloads a prebuilt uniffi-bindgen for one platform.",
)
