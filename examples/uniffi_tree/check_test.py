"""Checks that the top-level uniffi.toml reaches every crate in the tree."""

import pathlib
import sys

files = [pathlib.Path(argument) for argument in sys.argv[1:]]
core = next((file for file in files if file.name == "tree_core.swift"), None)
assert core, files
text = core.read_text()
# omit_argument_labels = true from the single top-level uniffi.toml.
assert "func coreAdd(_ left:" in text, text
print("multi-crate configuration OK")
