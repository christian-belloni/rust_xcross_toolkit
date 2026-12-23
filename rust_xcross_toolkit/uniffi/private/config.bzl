"""Utilities for staging UniFFI crate roots and global configuration files."""

load("@bazel_lib//lib:copy_file.bzl", "copy_file_action")

visibility(["//docs:__pkg__", "//rust_xcross_toolkit/uniffi:__pkg__"])

def toml_quote(value):
    """Quotes a string for use as a TOML basic string."""
    return "\"" + value.replace("\\", "\\\\").replace("\"", "\\\"") + "\""

def _relative_path(path, start):
    """Returns `path` relative to `start`, using `..` segments when needed."""
    path_parts = path.split("/")
    start_parts = start.split("/")
    common = 0
    for i in range(min(len(path_parts), len(start_parts))):
        if path_parts[i] != start_parts[i]:
            break
        common += 1
    parts = [".."] * (len(start_parts) - common)
    parts.extend(path_parts[common:])
    return "/".join(parts)

def stage_crate_root(ctx, crate_name, uniffi_toml = None, udls = []):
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
        udls: UDL files belonging to the crate.

    Returns:
        A struct with `path` (the crate root directory) and `files` (the staged
        files), or None when there is nothing to stage.
    """
    if not uniffi_toml and not udls:
        return None

    base = ctx.label.name + "/crate_roots/" + crate_name
    files = []

    if uniffi_toml:
        out = ctx.actions.declare_file(base + "/uniffi.toml")
        copy_file_action(ctx, uniffi_toml, out)
        files.append(out)

    for udl in udls:
        out = ctx.actions.declare_file(base + "/" + udl.basename)
        copy_file_action(ctx, udl, out)
        files.append(out)

    return struct(
        files = files,
        path = files[0].dirname,
    )

def write_global_config(ctx, out, crate_roots):
    """Writes a global UniFFI config file with a `[crate-roots]` section.

    Args:
        ctx: The rule context.
        out: The output file to write.
        crate_roots: Depset of (crate name, execroot-relative root path) tuples.
    """
    lines = ["[crate-roots]"]

    # Flattening is unavoidable to render TOML, but the depset keeps the merge
    # itself O(1) per target and deduplicates shared crate roots. Crate roots
    # are only staged for crates that actually have uniffi.toml or UDL files.
    for (crate, root) in sorted(crate_roots.to_list()):
        rel = _relative_path(root, out.dirname)
        lines.append("{} = {}".format(crate, toml_quote("./" + rel)))

    ctx.actions.write(out, "\n".join(lines) + "\n")
