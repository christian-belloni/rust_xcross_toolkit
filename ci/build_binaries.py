#!/usr/bin/env python3
"""Builds and packages the changed binaries for one platform, sequentially.

usage: build_binaries.py --triple <triple> --changed <tools> --tag <tag>
       [--platform <bazel flags>] [--dist <dir>] [--dry-run]
"""

import argparse
import json
import shlex
import subprocess
import sys

from binaries import TOOLS


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--triple", default="", help="One target triple.")
    parser.add_argument(
        "--targets",
        default="",
        help="JSON list of {triple, platform} built sequentially (overrides --triple).",
    )
    parser.add_argument("--changed", default="", help="Comma-separated tool keys.")
    parser.add_argument("--tag", required=True)
    parser.add_argument("--platform", default="", help="Extra Bazel flags for this platform.")
    parser.add_argument("--dist", default="dist")
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args()

    changed = {tool for tool in args.changed.split(",") if tool}
    unknown = changed - set(TOOLS)
    if unknown:
        parser.error("unknown tools: %s" % ", ".join(sorted(unknown)))
    tools = [tool for tool in TOOLS if tool in changed]

    if args.targets:
        targets = json.loads(args.targets)
    elif args.triple:
        targets = [{"triple": args.triple, "platform": args.platform}]
    else:
        parser.error("--triple or --targets is required")

    failures = []
    for target in targets:
        triple = target["triple"]
        platform = target.get("platform", "")
        for tool in tools:
            build = ["bazel", "build", "-c", "opt", TOOLS[tool]["target"]] + shlex.split(
                platform
            )
            package = [
                sys.executable,
                "ci/package_binary.py",
                tool,
                triple,
                args.tag,
                args.dist,
            ]
            if args.dry_run:
                print(" ".join(build))
                print(" ".join(package))
                continue
            # Keep going after a failure: one broken tool should not lose the
            # other binaries of this platform.
            if subprocess.run(build).returncode != 0:
                failures.append("%s (%s)" % (tool, triple))
                continue
            if subprocess.run(package).returncode != 0:
                failures.append("%s (%s)" % (tool, triple))

    if failures:
        sys.exit("failed: %s" % ", ".join(failures))


if __name__ == "__main__":
    main()
