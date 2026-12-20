"""Core UniFFI bindings generation helpers."""

load("//toolchains:uniffi_toolchain.bzl", "UNIFFI_TOOLCHAIN_TYPE")

visibility(["//docs:__pkg__", "//rust_xcross_toolkit/uniffi:__pkg__"])

_SHARED_LIBRARY_EXTENSIONS = [".dylib", ".so", ".dll"]
_STATIC_LIBRARY_EXTENSIONS = [".a", ".lib"]

def _library_kind(file):
    for extension in _SHARED_LIBRARY_EXTENSIONS:
        if file.basename.endswith(extension):
            return "shared"
    for extension in _STATIC_LIBRARY_EXTENSIONS:
        if file.basename.endswith(extension):
            return "static"
    return None

def library_from_target(target):
    """Returns (kind, file) for the shared or static library produced by `target`.

    Args:
        target: A target whose outputs include a shared or static library.

    Returns:
        A tuple `(kind, file)` where `kind` is "shared" or "static".
    """

    # Bounded exception to the "no to_list" guideline: these are a rule's own
    # direct outputs (a handful of files), not a transitive accumulation.
    files = target[DefaultInfo].files.to_list()

    # Prefer shared libraries: a Windows shared library also emits an import
    # library (`foo.dll.lib`) that would otherwise match as a static library.
    for file in files:
        if _library_kind(file) == "shared":
            return ("shared", file)
    for file in files:
        if _library_kind(file) == "static":
            return ("static", file)
    fail("No shared or static library found in %s" % target.label)

def static_library_from_target(target):
    """Returns the static library files produced by `target`.

    Args:
        target: A target (usually `rust_static_library`) whose outputs include a
            static library.

    Returns:
        A list of static library `File`s.
    """
    files = []
    for file in target[DefaultInfo].files.to_list():
        for extension in _STATIC_LIBRARY_EXTENSIONS:
            if file.basename.endswith(extension):
                files.append(file)
                break
    if not files:
        fail("No static library found in %s; `static_library` must be a rust_static_library" % target.label)
    return files

def _output_dir(ctx, language):
    """Execroot-relative output directory for `language`.

    Actions run from the execroot, so `--out-dir` must include the output
    configuration, the external repository (when the rule is loaded from one)
    and the package prefix, while `declare_file` paths are package-relative.
    """
    prefix = ctx.bin_dir.path
    if ctx.label.workspace_root:
        prefix += "/" + ctx.label.workspace_root
    if ctx.label.package:
        prefix += "/" + ctx.label.package
    return prefix + "/" + ctx.label.name + "/" + language

def bindings_outputs(ctx, language, crate_names):
    """Declares the files expected from a binding generator.

    UniFFI emits one module per crate contained in the compiled library, so
    every crate name must be declared up front.

    Args:
        ctx: The rule context.
        language: One of `swift`, `kotlin`, `python` or `ruby`.
        crate_names: Sorted list of every UniFFI crate in the library.

    Returns:
        A dict with `out_dir` (execroot-relative) and the declared `files`.
    """
    base = ctx.label.name + "/" + language
    out_dir = _output_dir(ctx, language)
    files = []
    for crate in crate_names:
        if language == "swift":
            files.extend([
                ctx.actions.declare_file(base + "/" + crate + ".swift"),
                ctx.actions.declare_file(base + "/" + crate + "FFI.h"),
                ctx.actions.declare_file(base + "/" + crate + "FFI.modulemap"),
            ])
        elif language == "kotlin":
            files.append(ctx.actions.declare_file(base + "/uniffi/{0}/{0}.kt".format(crate)))
        elif language == "python":
            files.append(ctx.actions.declare_file(base + "/" + crate + ".py"))
        elif language == "ruby":
            files.append(ctx.actions.declare_file(base + "/" + crate + ".rb"))
        else:
            fail("Unsupported UniFFI language: %s" % language)
    return {
        "files": files,
        "out_dir": out_dir,
    }

def run_bindgen(ctx, language, library, crate_names, config, crate_root_files):
    """Runs `uniffi-bindgen generate` for a single language.

    Args:
        ctx: The rule context.
        language: Binding language to generate.
        library: Compiled library to read UniFFI metadata from.
        crate_names: Sorted list of every UniFFI crate in the library.
        config: Optional global config file.
        crate_root_files: Depset of files staged into crate root directories.

    Returns:
        The list of generated files, in `bindings_outputs` order.
    """
    tool = ctx.toolchains[UNIFFI_TOOLCHAIN_TYPE].uniffi_bindgen
    outputs = bindings_outputs(ctx, language, crate_names)

    inputs = depset(
        direct = [library] + ([config] if config else []),
        transitive = [crate_root_files],
    )

    args = ctx.actions.args()
    args.add("generate")
    args.add(library)
    args.add("--language", language)
    args.add("--out-dir", outputs["out_dir"])

    # Formatting tools are not hermetic build inputs; leave output unformatted.
    args.add("--no-format")
    if config:
        args.add("--config", config)

    ctx.actions.run(
        inputs = inputs,
        executable = tool,
        arguments = [args],
        outputs = outputs["files"],
        mnemonic = "UniffiGenerate" + language.capitalize(),
        progress_message = "Generating UniFFI %s bindings for %%{label}" % language,
    )
    return outputs["files"]
