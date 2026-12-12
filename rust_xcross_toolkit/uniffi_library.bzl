"""The core `uniffi_bindgen` rule and the `uniffi_library` macro."""

load("@bazel_lib//lib:copy_file.bzl", "COPY_FILE_TOOLCHAINS")
load("@rules_rs//rs:rust_shared_library.bzl", "rust_shared_library")
load("@rules_rs//rs:rust_static_library.bzl", "rust_static_library")
load("//rust_xcross_toolkit:providers.bzl", "UniffiInfo")
load("//rust_xcross_toolkit/private:config.bzl", "stage_crate_root", "write_global_config")
load("//rust_xcross_toolkit/private:generate.bzl", "library_from_target", "run_bindgen", "static_library_from_target")
load("//toolchains:toolchain.bzl", "UNIFFI_TOOLCHAIN_TYPE")

_SUPPORTED_LANGUAGES = ["kotlin", "python", "ruby", "swift"]

def _uniffi_bindgen_impl(ctx):
    crate_name = ctx.attr.crate_name
    module_name = ctx.attr.module_name or crate_name
    (library_kind, library) = library_from_target(ctx.attr.library)

    for language in ctx.attr.languages:
        if language not in _SUPPORTED_LANGUAGES:
            fail("Unsupported UniFFI language %s; expected one of %s" % (language, _SUPPORTED_LANGUAGES))

    # UniFFI normally uses `cargo metadata` to find each crate's uniffi.toml and
    # UDL files. There is no Cargo workspace under Bazel, so we stage those
    # crate roots ourselves and hand UniFFI a `[crate-roots]` config instead.
    root = stage_crate_root(ctx, crate_name, ctx.file.uniffi_toml, ctx.file.udl)
    dep_infos = [dep[UniffiInfo] for dep in ctx.attr.deps]

    crate_roots = depset(
        direct = [(crate_name, root.path)] if root else [],
        transitive = [dep.crate_roots for dep in dep_infos],
    )
    crate_root_files = depset(
        direct = root.files if root else [],
        transitive = [dep.crate_root_files for dep in dep_infos],
    )

    config = None
    if root or dep_infos:
        config = ctx.actions.declare_file(ctx.label.name + "/global.toml")
        write_global_config(ctx, config, crate_roots)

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

    static_files = [library] if library_kind == "static" else []
    if ctx.attr.static_library:
        static_files.extend(static_library_from_target(ctx.attr.static_library))

    return [
        DefaultInfo(files = depset(swift_files + kotlin_files + python_files + ruby_files)),
        UniffiInfo(
            crate_name = crate_name,
            crate_root_files = crate_root_files,
            crate_roots = crate_roots,
            ffi_header = depset(swift_files[1:2]),
            ffi_modulemap = depset(swift_files[2:3]),
            kotlin_srcs = depset(kotlin_files),
            python_srcs = depset(python_files),
            ruby_srcs = depset(ruby_files),
            shared_library = depset([library] if library_kind == "shared" else []),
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
        "uniffi_toml": attr.label(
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
            doc = "Compiled shared or static library to read UniFFI metadata from.",
            mandatory = True,
        ),
        "module_name": attr.string(
            doc = "Foreign module name; defaults to crate_name and must match ffi_module_name in uniffi.toml.",
        ),
        "static_library": attr.label(
            doc = "Optional additional static library to expose for native linking (Swift, Android).",
        ),
        "udl": attr.label(
            allow_single_file = [".udl"],
            doc = "Optional UDL file for legacy UDL-based crates.",
        ),
    },
    doc = """Generates foreign-language bindings for a compiled UniFFI Rust library.

Runs `uniffi-bindgen generate` for each requested language and exposes the
results through `UniffiInfo`. The compiled library must export UniFFI metadata,
which both `rust_shared_library` and `rust_static_library` do for crates using
the `uniffi` crate. Reading metadata from a static library lets Swift targets
avoid building the crate twice.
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
        uniffi_toml = None,
        udl = None,
        static = False,
        visibility = None,
        shared_kwargs = {},
        static_kwargs = {},
        **kwargs):
    """Builds a Rust library together with its generated UniFFI bindings.

    Both a shared and a static library target are declared, but Bazel only
    builds what is actually requested. Swift bindings read metadata from and
    link against the static library, so a Swift-only library never compiles the
    crate twice.

    Args:
        name: Name of the resulting `uniffi_bindgen` target.
        crate_name: Rust crate name; also the UniFFI namespace.
        srcs: Rust sources.
        languages: Binding languages to generate.
        deps: Rust dependencies.
        uniffi_deps: Other `uniffi_library` targets this library depends on.
        uniffi_toml: Optional `uniffi.toml` for the crate.
        udl: Optional UDL file for legacy UDL-based crates.
        static: Also expose a static library when Swift bindings are not
            generated. Swift bindings always use a static library for linking.
        visibility: Visibility applied to every generated target.
        shared_kwargs: Extra attributes for the `_shared` Rust target, merged
            over `kwargs`.
        static_kwargs: Extra attributes for the `_static` Rust target, merged
            over `kwargs`.
        **kwargs: Forwarded to both underlying rules_rs Rust rules.
    """
    if not srcs:
        fail("uniffi_library '%s' requires at least one Rust source in srcs" % name)
    if not languages:
        fail("uniffi_library '%s' requires at least one language" % name)
    for reserved in ["crate_name", "deps", "srcs"]:
        if reserved in shared_kwargs or reserved in static_kwargs:
            fail("uniffi_library '%s': %s is a reserved argument" % (name, reserved))

    has_swift = False
    has_other = False
    for language in languages:
        if language == "swift":
            has_swift = True
        else:
            has_other = True

    # `kwargs` apply to both Rust targets; the per-target dicts win on conflict.
    common = dict(kwargs)
    if "edition" not in common:
        common["edition"] = "2024"
    shared_attrs = dict(common)
    shared_attrs.update(shared_kwargs)
    static_attrs = dict(common)
    static_attrs.update(static_kwargs)

    rust_shared_library(
        name = name + "_shared",
        srcs = srcs,
        crate_name = crate_name,
        deps = deps,
        visibility = visibility,
        **shared_attrs
    )

    rust_static_library(
        name = name + "_static",
        srcs = srcs,
        crate_name = crate_name,
        deps = deps,
        visibility = visibility,
        **static_attrs
    )

    # Swift only needs the static library (metadata + linking). Other languages
    # need the shared library at runtime.
    metadata_label = ":" + name + "_static" if has_swift and not has_other else ":" + name + "_shared"

    static_label = None
    if (has_swift and has_other) or (static and not has_swift):
        static_label = ":" + name + "_static"

    uniffi_bindgen(
        name = name,
        crate_name = crate_name,
        uniffi_toml = uniffi_toml,
        deps = uniffi_deps,
        languages = languages,
        library = metadata_label,
        static_library = static_label,
        udl = udl,
        visibility = visibility,
    )
