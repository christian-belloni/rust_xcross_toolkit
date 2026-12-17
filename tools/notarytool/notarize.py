#!/usr/bin/env python3
"""Notarizes a macOS package with notarytool and staples the ticket."""

import argparse
import json
import os
import shutil
import subprocess
import sys
import time


def find_tool(name):
    """Resolves an Xcode tool through xcrun, honoring DEVELOPER_DIR."""
    result = subprocess.run(
        ["/usr/bin/xcrun", "--find", name],
        check=True,
        capture_output=True,
        text=True,
    )
    return result.stdout.strip()


def resolved(path):
    """Returns the real path: notarytool rejects symlinks, which Bazel uses for sandbox inputs."""
    return os.path.realpath(path)


def _auth_args(key, key_id, issuer, profile):
    if profile:
        return ["--keychain-profile", profile]
    argv = [
        "--key", key,
        "--key-id", key_id,
    ]
    # Individual API keys have no issuer id.
    if issuer:
        argv += ["--issuer", issuer]
    return argv


def notarytool_argv(tool, path, key, key_id, issuer, profile = ""):
    return [tool, "submit", path] + _auth_args(key, key_id, issuer, profile) + ["--output-format", "json"]


def notarytool_info_argv(tool, submission, key, key_id, issuer, profile = ""):
    return [tool, "info", submission] + _auth_args(key, key_id, issuer, profile) + ["--output-format", "json"]


def stapler_argv(tool, action, path):
    return [tool, action, path]


def notarization_result(output):
    """Returns (status, submission id) from notarytool's JSON output."""
    data = json.loads(output)
    return data.get("status", ""), data.get("id", "")


def _run(argv, what):
    result = subprocess.run(argv, capture_output=True, text=True)
    if result.returncode != 0:
        raise SystemExit(
            "{} exited with {}\n{}\n{}".format(
                what, result.returncode, result.stdout, result.stderr
            )
        )
    return result.stdout


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--input", required=True)
    parser.add_argument("--output", required=True)
    parser.add_argument("--key", default="")
    parser.add_argument("--key-id", default="")
    parser.add_argument("--issuer", default="")
    parser.add_argument("--keychain-profile", default="")
    parser.add_argument("--staple", action="store_true")
    parser.add_argument("--notarytool", default="")
    parser.add_argument("--stapler", default="")
    parser.add_argument("--poll-interval", type=int, default=20)
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args()

    if args.dry_run:
        shutil.copyfile(args.input, args.output)
        return

    if not args.keychain_profile and not args.key:
        raise SystemExit("either --key or --keychain-profile is required")

    notarytool = args.notarytool or find_tool("notarytool")
    status, submission = notarization_result(
        _run(
            notarytool_argv(
                notarytool,
                resolved(args.input),
                resolved(args.key) if args.key else "",
                args.key_id,
                args.issuer,
                args.keychain_profile,
            ),
            "notarytool",
        )
    )
    if not submission:
        raise SystemExit("notarytool returned no submission id")

    # Report progress while Apple processes the submission.
    while status == "In Progress" or not status:
        print(
            "notarization {}: {}".format(submission, status or "submitted"),
            file=sys.stderr,
        )
        time.sleep(args.poll_interval)
        status, _ = notarization_result(
            _run(
                notarytool_info_argv(
                    notarytool,
                    submission,
                    resolved(args.key) if args.key else "",
                    args.key_id,
                    args.issuer,
                    args.keychain_profile,
                ),
                "notarytool info",
            )
        )

    print("notarization {}: {}".format(submission, status), file=sys.stderr)
    if status != "Accepted":
        raise SystemExit(
            "notarization {} finished with {}; see 'notarytool log {}'".format(
                submission, status, submission
            )
        )

    shutil.copyfile(args.input, args.output)
    if args.staple:
        stapler = args.stapler or find_tool("stapler")
        for action in ["staple", "validate"]:
            _run(stapler_argv(stapler, action, args.output), "stapler " + action)


if __name__ == "__main__":
    main()
