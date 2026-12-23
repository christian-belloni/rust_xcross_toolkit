#!/usr/bin/env python3
"""Fails when a rule action inherits the client environment but can run remotely.

`use_default_shell_env = True` makes the action key depend on the invoking
machine's environment and forwards it to remote workers. Actions marked
`no-remote` run locally, where that is acceptable; every other action should
pass an explicit `env` instead.
"""

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
ACTION = re.compile(r"ctx\.actions\.(run|run_shell)\(")


def enclosing_action(lines, index):
    """Returns (start, end) line indexes of the action call around index."""
    start = index
    while start >= 0 and not ACTION.search(lines[start]):
        start -= 1
    if start < 0:
        return index, index
    depth = 0
    for end in range(start, len(lines)):
        depth += lines[end].count("(") - lines[end].count(")")
        if depth <= 0 and end > start:
            return start, end
        if depth <= 0 and end == start:
            continue
    return start, len(lines) - 1


def without_literal_no_remote(lines, start, end):
    """True when the action passes a no-remote execution_requirements value."""
    block = "\n".join(lines[start:end + 1])
    if "no-remote" in block:
        return True

    # execution_requirements = <variable>; find that variable's definition.
    match = re.search(r"execution_requirements\s*=\s*(\w+)", block)
    if not match:
        return False
    variable = match.group(1)
    for index in range(start - 1, -1, -1):
        if re.match(r"def\s+", lines[index]):
            return False
        if re.match(r"\s*%s\s*=\s*\{" % re.escape(variable), lines[index]):
            depth = 0
            for end_index in range(index, start):
                depth += lines[end_index].count("{") - lines[end_index].count("}")
                if depth <= 0:
                    return "no-remote" in "\n".join(lines[index:end_index + 1])
    return False


def findings():
    for path in sorted((ROOT / "rust_xcross_toolkit").rglob("*.bzl")):
        lines = path.read_text().splitlines()
        for index, line in enumerate(lines):
            if "use_default_shell_env = True" not in line:
                continue
            start, end = enclosing_action(lines, index)
            if without_literal_no_remote(lines, start, end):
                continue
            block = "\n".join(lines[start:end + 1])
            mnemonic = re.search(r'mnemonic = "([^"]+)"', block)
            yield "%s:%d %s" % (
                path.relative_to(ROOT),
                index + 1,
                mnemonic.group(1) if mnemonic else "action",
            )


def main():
    problems = list(findings())
    if problems:
        print("actions inherit the shell environment but are not no-remote:", file=sys.stderr)
        for problem in problems:
            print("  " + problem, file=sys.stderr)
        return 1
    print("remote execution check OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
