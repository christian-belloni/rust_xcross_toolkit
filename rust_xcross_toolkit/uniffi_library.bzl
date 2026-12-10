"""The core `uniffi_bindgen` rule and the `uniffi_library` macro."""

load("@bazel_lib//lib:copy_file.bzl", "COPY_FILE_TOOLCHAINS")
load("@rules_rs//rs:rust_shared_library.bzl", "rust_shared_library")
load("@rules_rs//rs:rust_static_library.bzl", "rust_static_library")
load("//rust_xcross_toolkit:providers.bzl", "UniffiInfo")
load("//rust_xcross_toolkit/private:config.bzl", "stage_crate_root", "write_global_config")
load("//rust_xcross_toolkit/private:generate.bzl", "run_bindgen", "shared_library_from_target", "static_library_from_target")
load("//toolchains:toolchain.bzl", "UNIFFI_TOOLCHAIN_TYPE")

_SUPPORTED_LANGUAGES = ["kotlin", "python", "ruby", "swift"]

def _visit_crate_roots(info, roots, seen):
    if info.crate_name in seen:
        return
    seen[info.crate_name] = True
    if info.crate_root:
        roots[info.crate_name] = info.crate_root
    for dep in info.deps:
        _visit_crate_roots(dep, roots, seen)

def _collect_crate_roots(dep_infos):
    """Walks UniffiInfo deps and returns a dict of crate name -> staged root."""
    roots = {}
    seen = {}
    for info in dep_infos:
        _visit_crate_roots(info, roots, seen)
    return roots

def _uniffi_bindgen_impl(ctx):
    crate_name = ctx.attr.crate_name
    module_name = ctx.attr.module_name or crate_name
    library = shared_library_from_target(ctx.attr.library)

    for language in ctx.attr.languages:
        if language not in _SUPPORTED_LANGUAGES:
            fail("Unsupported UniFFI language %s; expected one of %s" % (language, _SUPPORTED_LANGUAGES))

    # UniFFI normally uses `cargo metadata` to find each crate's uniffi.toml and
    # UDL files. There is no Cargo workspace under Bazel, so we stage those
    # crate roots ourselves and hand UniFFI a `[crate-roots]` config instead.
    crate_roots = {}
    root = stage_crate_root(ctx, crate_name, ctx.file.crate_root, ctx.file.udl)
    if root:
        crate_roots[crate_name] = root

    dep_infos = [dep[UniffiInfo] for dep in ctx.attr.deps]
    crate_roots.update(_collect_crate_roots(dep_infos))

    config = None
    if crate_roots:
        config = ctx.actions.declare_file(ctx.label.name + "/global.toml")
        write_global_config(ctx, config, crate_roots)

    crate_root_files = []
    for root in crate_roots.values():
        crate_root_files.extend(root.files)

    swift_files = []
    kotlin_files = []
    python_files = []
    ruby_files = []
    for language in ctx.attr.languages:
        files = run_bindgen(ctx, language, library, crate_name, module_name, config, crate_root_files)
        if language == "swift":
            swift_files = files
        elif language == "kotlin":
            kotlin_files = files
        elif language == "python":
            python_files = files
        elif language == "ruby":
            ruby_files = files

    static_files = []
    if ctx.attr.static_library:
        static_files = static_library_from_target(ctx.attr.static_library)

    return [
        DefaultInfo(files = depset(swift_files + kotlin_files + python_files + ruby_files)),
        UniffiInfo(
            crate_name = crate_name,
            crate_root = root,
            deps = dep_infos,
            ffi_header = depset(swift_files[1:2]),
            ffi_modulemap = depset(swift_files[2:3]),
            kotlin_srcs = depset(kotlin_files),
            python_srcs = depset(python_files),
            ruby_srcs = depset(ruby_files),
            shared_library = depset([library]),
            static_library = depset(static_files),
            swift_srcs = depset(swift_files[0:1]),
        ),
    ]

uniffi_bindgen = rule(
    implementation = _uniffi_bindgen_impl,
    attrs = {
        "crate_name": attr.string(
            doc = "Rust crate name; also the UniFFI namespace.",
            mandatory = True,
        ),
        "crate_root": attr.label(
            allow_single_file = [".toml"],
            doc = "The crate's uniffi.toml, if any.",
        ),
        "deps": attr.label_list(
            doc = "Other UniFFI libraries this library depends on.",
            providers = [UniffiInfo],
        ),
        "languages": attr.string_list(
            default = ["swift"],
            doc = "Binding languages to generate: swift, kotlin, python, ruby.",
        ),
        "library": attr.label(
            doc = "Compiled shared library (usually rust_shared_library) to read metadata from.",
            mandatory = True,
        ),
        "module_name": attr.string(
            doc = "Foreign module name; defaults to crate_name and must match ffi_module_name in uniffi.toml.",
        ),
        "static_library": attr.label(
            doc = "Optional compiled static library to expose for native linking (Swift, Android).",
        ),
        "udl": attr.label(
            allow_single_file = [".udl"],
            doc = "Optional UDL file for legacy UDL-based crates.",
        ),
    },
    doc = """Generates foreign-language bindings for a compiled UniFFI Rust library.

Runs `uniffi-bindgen generate --library` for each requested language and exposes
the results through `UniffiInfo`. The compiled library must export UniFFI
metadata, which `rust_shared_library` does for crates using the `uniffi` crate.
""",
    toolchains = COPY_FILE_TOOLCHAINS + [UNIFFI_TOOLCHAIN_TYPE],
)

def uniffi_library(
        name,
        crate_name,
        srcs,
        languages = ["swift"],
        deps = [],
        uniffi_deps = [],
        crate_root = None,
        udl = None,
        static = True,
        visibility = None,
        **kwargs):
    """Builds a Rust library together with its generated UniFFI bindings.

    Args:
        name: Name of the resulting `uniffi_bindgen` target.
        crate_name: Rust crate name; also the UniFFI namespace.
        srcs: Rust sources.
        languages: Binding languages to generate.
        deps: Rust dependencies.
        uniffi_deps: Other `uniffi_library` targets this library depends on.
        crate_root: Optional `uniffi.toml` for the crate.
        udl: Optional UDL file for legacy UDL-based crates.
        static: Whether to also build a static library for native linking.
        visibility: Visibility applied to every generated target.
        **kwargs: Forwarded to the underlying rules_rs Rust rules.
    """
    edition = kwargs.pop("edition", "2021")

    rust_shared_library(
        name = name + "_shared",
        crate_name = crate_name,
        srcs = srcs,
        deps = deps,
        edition = edition,
        visibility = visibility,
        **kwargs
    )

    static_label = None
    if static:
        rust_static_library(
            name = name + "_static",
            crate_name = crate_name,
            srcs = srcs,
            deps = deps,
            edition = edition,
            visibility = visibility,
            **kwargs
        )
        static_label = ":" + name + "_static"

    uniffi_bindgen(
        name = name,
        crate_name = crate_name,
        crate_root = crate_root,
        deps = uniffi_deps,
        languages = languages,
        library = ":" + name + "_shared",
        static_library = static_label,
        udl = udl,
        visibility = visibility,
    )
