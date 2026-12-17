"""A lightweight stand-in for uniffi_bindgen used by the performance canary."""

load("//rust_xcross_toolkit/uniffi:providers.bzl", "UniffiInfo")

def _fake_uniffi_impl(ctx):
    dep_infos = [dep[UniffiInfo] for dep in ctx.attr.deps]

    root = ctx.actions.declare_file(ctx.label.name + "/crate_roots/" + ctx.attr.crate_name + "/uniffi.toml")
    ctx.actions.write(root, "# fake crate root\n")

    return [UniffiInfo(
        crate_name = ctx.attr.crate_name,
        crate_root_files = depset(
            direct = [root],
            transitive = [dep.crate_root_files for dep in dep_infos],
        ),
        crate_roots = depset(
            direct = [(ctx.attr.crate_name, root.dirname)],
            transitive = [dep.crate_roots for dep in dep_infos],
        ),
        ffi_header = depset(),
        ffi_modulemap = depset(),
        kotlin_srcs = depset(),
        python_srcs = depset(),
        ruby_srcs = depset(),
        shared_library = depset(),
        static_library = depset(),
        swift_srcs = depset(),
    )]

fake_uniffi = rule(
    implementation = _fake_uniffi_impl,
    attrs = {
        "crate_name": attr.string(mandatory = True),
        "deps": attr.label_list(providers = [UniffiInfo]),
    },
    doc = "Produces UniffiInfo without compiling Rust, for analysis-time profiling.",
)

def uniffi_chain(name, length):
    """Declares a linear chain of `fake_uniffi` targets.

    Args:
        name: Prefix for the generated targets; the last one is `<name>_<length - 1>`.
        length: Number of targets in the chain.
    """
    fake_uniffi(name = name + "_0", crate_name = name + "_0")
    for i in range(1, length):
        fake_uniffi(
            name = "%s_%d" % (name, i),
            crate_name = "%s_%d" % (name, i),
            deps = [":%s_%d" % (name, i - 1)],
        )
