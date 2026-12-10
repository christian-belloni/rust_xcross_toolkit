"""Utilities for staging UniFFI crate roots and global configuration files."""

load("@bazel_lib//lib:copy_file.bzl", "copy_file_action")

def toml_quote(value):
    """Quotes a string for use as a TOML basic string."""
    return "\"" + value.replace("\\", "\\\\").replace("\"", "\\\"") + "\""

def stage_crate_root(ctx, crate_name, uniffi_toml = None, udl = None):
    """Stages a directory that UniFFI can use as a crate root.

    UniFFI's library mode locates `<crate-root>/uniffi.toml` and
    `<crate-root>/*.udl` for every crate referenced from a library. Bazel has no
    Cargo workspace, so we materialize those roots ourselves and point UniFFI at
    them through `[crate-roots]`.

    Files are placed with bazel-lib's hermetic `copy_file_action`, so no shell
    builtins are involved. There is no mkdir: Bazel creates the parent
    directory of every declared output, and the crate root is simply that
    directory.

    Args:
        ctx: The rule context.
        crate_name: Name of the crate the root belongs to.
        uniffi_toml: Optional `uniffi.toml` file for the crate.
        udl: Optional UDL file for the crate.

    Returns:
        A struct with `path` (the crate root directory) and `files` (the staged
        files), or None when there is nothing to stage.
    """
    if not uniffi_toml and not udl:
        return None

    base = ctx.label.name + "/crate_roots/" + crate_name
    files = []

    if uniffi_toml:
        out = ctx.actions.declare_file(base + "/uniffi.toml")
        copy_file_action(ctx, uniffi_toml, out)
        files.append(out)

    if udl:
        out = ctx.actions.declare_file(base + "/" + udl.basename)
        copy_file_action(ctx, udl, out)
        files.append(out)

    return struct(
        files = files,
        path = files[0].dirname,
    )

def write_global_config(ctx, out, crate_roots):
    """Writes a global UniFFI config file with a `[crate-roots]` section.

    Paths are written relative to the config file's directory, as documented
    for `[crate-roots]`.

    Args:
        ctx: The rule context.
        out: The output file to write.
        crate_roots: Dict mapping crate name to a staged root struct.
    """
    lines = ["[crate-roots]"]
    for crate in sorted(crate_roots):
        root = crate_roots[crate]
        prefix = out.dirname + "/"
        rel = root.path[len(prefix):] if root.path.startswith(prefix) else root.path
        lines.append("{} = {}".format(crate, toml_quote("./" + rel)))
    ctx.actions.write(out, "\n".join(lines) + "\n")
