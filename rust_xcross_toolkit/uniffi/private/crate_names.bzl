"""Collects the names of UniFFI-enabled Rust crates from a dependency graph."""

load("@rules_rust//rust/private:providers.bzl", "CrateInfo")

visibility(["//docs:__pkg__", "//rust_xcross_toolkit/uniffi:__pkg__"])

CrateNamesInfo = provider(
    doc = "UniFFI-enabled Rust crate names collected from a dependency graph.",
    fields = {
        "names": "Depset of crate names.",
    },
)

def _uniffi_crate_names_aspect_impl(target, ctx):
    names = []
    transitive = []

    # A crate is treated as UniFFI-enabled when it directly depends on the
    # `uniffi` crate. Re-exported dependencies can be listed explicitly with
    # the `crate_names` attribute instead.
    if CrateInfo in target:
        for dep in getattr(ctx.rule.attr, "deps", []):
            if CrateInfo in dep and dep[CrateInfo].name == "uniffi":
                names.append(target[CrateInfo].name)
                break

    for dep in getattr(ctx.rule.attr, "deps", []):
        if CrateNamesInfo in dep:
            transitive.append(dep[CrateNamesInfo].names)

    return [CrateNamesInfo(names = depset(direct = names, transitive = transitive))]

uniffi_crate_names_aspect = aspect(
    implementation = _uniffi_crate_names_aspect_impl,
    attr_aspects = ["deps"],
    doc = "Collects the names of Rust crates that depend on `uniffi`.",
    provides = [CrateNamesInfo],
)
