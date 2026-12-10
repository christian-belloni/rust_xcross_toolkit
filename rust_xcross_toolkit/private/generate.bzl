"""Core UniFFI bindings generation helpers."""

load("//toolchains:toolchain.bzl", "UNIFFI_TOOLCHAIN_TYPE")

_SHARED_LIBRARY_EXTENSIONS = [".dylib", ".so", ".dll"]
_STATIC_LIBRARY_EXTENSIONS = [".a", ".lib"]

def shared_library_from_target(target):
    """Returns the shared library produced by `target`.

    Args:
        target: A target (usually `rust_shared_library`) whose outputs include a
            shared library.

    Returns:
        The shared library `File`.
    """
    for file in target[DefaultInfo].files.to_list():
        for extension in _SHARED_LIBRARY_EXTENSIONS:
            if file.basename.endswith(extension):
                return file
    fail("No shared library found in %s; `library` must be a rust_shared_library" % target.label)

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
    configuration and package prefix, while `declare_file` paths are
    package-relative.
    """
    prefix = ctx.bin_dir.path
    if ctx.label.package:
        prefix += "/" + ctx.label.package
    return prefix + "/" + ctx.label.name + "/" + language

def bindings_outputs(ctx, language, crate_name, module_name):
    """Declares the files expected from a binding generator.

    Args:
        ctx: The rule context.
        language: One of `swift`, `kotlin`, `python` or `ruby`.
        crate_name: Rust crate name (used as the UniFFI namespace).
        module_name: Foreign module name (Swift FFI module).

    Returns:
        A dict with `out_dir` (execroot-relative) and the declared `files`.
    """
    base = ctx.label.name + "/" + language
    out_dir = _output_dir(ctx, language)
    if language == "swift":
        return {
            "files": [
                ctx.actions.declare_file(base + "/" + module_name + ".swift"),
                ctx.actions.declare_file(base + "/" + module_name + "FFI.h"),
                ctx.actions.declare_file(base + "/" + module_name + "FFI.modulemap"),
            ],
            "out_dir": out_dir,
        }
    if language == "kotlin":
        return {
            "files": [ctx.actions.declare_file(base + "/uniffi/{0}/{0}.kt".format(crate_name))],
            "out_dir": out_dir,
        }
    if language == "python":
        return {
            "files": [ctx.actions.declare_file(base + "/" + crate_name + ".py")],
            "out_dir": out_dir,
        }
    if language == "ruby":
        return {
            "files": [ctx.actions.declare_file(base + "/" + crate_name + ".rb")],
            "out_dir": out_dir,
        }
    fail("Unsupported UniFFI language: %s" % language)

def run_bindgen(ctx, language, library, crate_name, module_name, config, crate_root_files):
    """Runs `uniffi-bindgen generate` for a single language.

    Args:
        ctx: The rule context.
        language: Binding language to generate.
        library: Compiled shared library to read UniFFI metadata from.
        crate_name: Rust crate name.
        module_name: Foreign module name (Swift FFI module).
        config: Optional global config file.
        crate_root_files: Files staged into crate root directories.

    Returns:
        The list of generated files, in `bindings_outputs` order.
    """
    tool = ctx.toolchains[UNIFFI_TOOLCHAIN_TYPE].uniffi_bindgen
    outputs = bindings_outputs(ctx, language, crate_name, module_name)

    inputs = [library] + crate_root_files
    arguments = [
        "generate",
        library.path,
        "--language",
        language,
        "--out-dir",
        outputs["out_dir"],
        # Formatting tools are not hermetic build inputs; leave output unformatted.
        "--no-format",
    ]
    if config:
        inputs.append(config)
        arguments += ["--config", config.path]

    ctx.actions.run(
        inputs = inputs,
        executable = tool,
        arguments = arguments,
        outputs = outputs["files"],
        mnemonic = "UniffiGenerate" + language.capitalize(),
        progress_message = "Generating UniFFI %s bindings for %%{label}" % language,
    )
    return outputs["files"]
