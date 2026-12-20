"""Repository rule for the prebuilt rcodesign binary."""
visibility(["//rust_xcross_toolkit/signing:__pkg__"])

_DEFAULT_URL_TEMPLATE = "https://github.com/indygreg/apple-platform-rs/releases/download/apple-codesign%2F{version}/apple-codesign-{version}-{triple}.{ext}"

def _host_triple(rctx):
    os_name = rctx.os.name.lower()
    arch = rctx.os.arch.lower()

    if "mac" in os_name or "darwin" in os_name:
        os_part = "apple-darwin"
    elif "linux" in os_name:
        os_part = "unknown-linux-musl"
    elif "windows" in os_name:
        os_part = "pc-windows-msvc"
    else:
        fail("Unsupported host OS for prebuilt rcodesign: %s" % os_name)

    if arch in ["aarch64", "arm64"]:
        cpu = "aarch64"
    elif arch in ["x86_64", "amd64"]:
        cpu = "x86_64"
    else:
        fail("Unsupported host architecture for prebuilt rcodesign: %s" % arch)

    return cpu + "-" + os_part

def _binary_path(rctx, triple, binary):
    candidates = [binary]
    if rctx.attr.version:
        candidates.append("apple-codesign-%s-%s/%s" % (rctx.attr.version, triple, binary))
    for candidate in candidates:
        if rctx.path(candidate).exists:
            return candidate
    fail("No %s found in the downloaded archive; expected one of %s" % (binary, candidates))

def _rcodesign_binary_repository_impl(rctx):
    triple = rctx.attr.triple or _host_triple(rctx)
    windows = "windows" in triple
    binary = "rcodesign.exe" if windows else "rcodesign"

    url = rctx.attr.urls.get(triple)
    if not url:
        if not rctx.attr.version:
            fail("Either `urls` or `version` must be set for rcodesign.toolchain()")
        url = (rctx.attr.url_template or _DEFAULT_URL_TEMPLATE).format(
            version = rctx.attr.version,
            triple = triple,
            ext = "zip" if windows else "tar.gz",
        )
    sha256 = rctx.attr.sha256s.get(triple, "")

    rctx.download_and_extract(url = url, sha256 = sha256)

    path = _binary_path(rctx, triple, binary)

    # Expose the binary at a stable path: runfiles lookups (the codesign
    # wrapper) must not depend on the archive layout. A subdirectory keeps the
    # file name free to differ from the "rcodesign" filegroup target.
    stable = "bin/" + binary
    result = rctx.execute(["mkdir", "-p", "bin"])
    if result.return_code != 0:
        fail("Failed to create the bin directory: %s" % result.stderr)
    if path != stable:
        if windows:
            result = rctx.execute([
                "cmd",
                "/c",
                "copy",
                path.replace("/", "\\"),
                stable.replace("/", "\\"),
            ])
            if result.return_code != 0:
                fail("Failed to copy the rcodesign binary: %s" % result.stderr)
        else:
            rctx.symlink(path, stable)

    # Extracted archives lose the executable bit on some platforms.
    if not windows:
        result = rctx.execute(["chmod", "+x", stable])
        if result.return_code != 0:
            fail("Failed to chmod the rcodesign binary: %s" % result.stderr)

    rctx.file("BUILD.bazel", """
filegroup(
    name = "rcodesign",
    srcs = ["{stable}"],
    visibility = ["//visibility:public"],
)
""".format(stable = stable))

rcodesign_binary_repository = repository_rule(
    implementation = _rcodesign_binary_repository_impl,
    attrs = {
        "sha256s": attr.string_dict(
            doc = "Optional SHA-256 of the archive, keyed by host triple.",
        ),
        "triple": attr.string(
            doc = "Override the detected host triple (for testing).",
        ),
        "url_template": attr.string(
            doc = "URL template with {version}, {triple} and {ext} placeholders.",
        ),
        "urls": attr.string_dict(
            doc = "Optional archive URL, keyed by host triple.",
        ),
        "version": attr.string(
            doc = "apple-codesign release version, e.g. 0.29.0.",
        ),
    },
    doc = "Downloads a prebuilt rcodesign for the host platform.",
)
