#!/usr/bin/env python3
"""Notarizes a macOS package with notarytool and staples the ticket."""

import argparse
import json
import os
import shutil
import subprocess


def resolved(path):
    """Returns the real path: notarytool rejects symlinks, which Bazel uses for sandbox inputs."""
    return os.path.realpath(path)


def find_tool(name):
    """Resolves an Xcode tool through xcrun, honoring DEVELOPER_DIR."""
    result = subprocess.run(
        ["/usr/bin/xcrun", "--find", name],
        check=True,
        capture_output=True,
        text=True,
    )
    return result.stdout.strip()


def notarytool_argv(tool, path, key, key_id, issuer):
    argv = [
        tool, "submit", path,
        "--key", key,
        "--key-id", key_id,
    ]
    # Individual API keys have no issuer id.
    if issuer:
        argv += ["--issuer", issuer]
    return argv + ["--wait", "--output-format", "json"]


def stapler_argv(tool, action, path):
    return [tool, action, path]


def notarization_result(output):
    """Returns (status, submission id) from notarytool's JSON output."""
    data = json.loads(output)
    return data.get("status", ""), data.get("id", "")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--input", required=True)
    parser.add_argument("--output", required=True)
    parser.add_argument("--key", required=True)
    parser.add_argument("--key-id", required=True)
    parser.add_argument("--issuer", default="")
    parser.add_argument("--staple", action="store_true")
    parser.add_argument("--notarytool", default="")
    parser.add_argument("--stapler", default="")
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args()

    if args.dry_run:
        shutil.copyfile(args.input, args.output)
        return

    notarytool = args.notarytool or find_tool("notarytool")
    result = subprocess.run(
        notarytool_argv(
            notarytool,
            resolved(args.input),
            resolved(args.key),
            args.key_id,
            args.issuer,
        ),
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        raise SystemExit(
            "notarytool exited with {}\n{}\n{}".format(
                result.returncode, result.stdout, result.stderr
            )
        )
    status, submission = notarization_result(result.stdout)
    if status != "Accepted":
        raise SystemExit("notarization {} finished with {}".format(submission, status))

    shutil.copyfile(args.input, args.output)
    if args.staple:
        stapler = args.stapler or find_tool("stapler")
        for action in ["staple", "validate"]:
            result = subprocess.run(
                stapler_argv(stapler, action, args.output),
                capture_output=True,
                text=True,
            )
            if result.returncode != 0:
                raise SystemExit(
                    "stapler {} exited with {}\n{}\n{}".format(
                        action, result.returncode, result.stdout, result.stderr
                    )
                )


if __name__ == "__main__":
    main()
