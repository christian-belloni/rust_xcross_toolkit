#!/usr/bin/env python3
"""Notarizes a macOS package with notarytool, in separate steps.

Subcommands:
  submit  uploads the artifact and records the submission id
  wait    polls the submission until it leaves "In Progress"
  staple  attaches the ticket to the artifact (or copies it)
"""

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
    return os.path.realpath(path) if path else ""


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


def read_json(path):
    with open(path) as f:
        return json.load(f)


def write_json(path, value):
    with open(path, "w") as f:
        json.dump(value, f, indent=2, sort_keys=True)
        f.write("\n")


def progress_line(submission, status):
    return "notarization {}: {}".format(submission, status or "submitted")


def _run(argv, what):
    result = subprocess.run(argv, capture_output=True, text=True)
    if result.returncode != 0:
        raise SystemExit(
            "{} exited with {}\n{}\n{}".format(
                what, result.returncode, result.stdout, result.stderr
            )
        )
    return result.stdout


def _auth_from(args):
    if not args.keychain_profile and not args.key:
        raise SystemExit("either --key or --keychain-profile is required")
    return (
        resolved(args.key),
        args.key_id,
        args.issuer,
        args.keychain_profile,
    )


def submit(args):
    if args.dry_run:
        write_json(args.output, {"id": "dry-run", "status": "In Progress"})
        return

    key, key_id, issuer, profile = _auth_from(args)
    notarytool = args.notarytool or find_tool("notarytool")
    status, submission = notarization_result(
        _run(
            notarytool_argv(notarytool, resolved(args.input), key, key_id, issuer, profile),
            "notarytool",
        )
    )
    if not submission:
        raise SystemExit("notarytool returned no submission id")
    write_json(args.output, {"id": submission, "status": status})


def wait(args):
    submission = read_json(args.submission).get("id", "")
    if not submission:
        raise SystemExit("{} has no submission id".format(args.submission))

    if args.dry_run:
        write_json(args.output, {"id": submission, "status": "Accepted"})
        return

    key, key_id, issuer, profile = _auth_from(args)
    notarytool = args.notarytool or find_tool("notarytool")
    status = read_json(args.submission).get("status", "")
    deadline = time.time() + args.timeout

    while status == "In Progress" or not status:
        print(progress_line(submission, status), file=sys.stderr)
        if time.time() > deadline:
            raise SystemExit("timed out waiting for notarization {}".format(submission))
        time.sleep(args.poll_interval)
        status, _ = notarization_result(
            _run(
                notarytool_info_argv(notarytool, submission, key, key_id, issuer, profile),
                "notarytool info",
            )
        )

    print(progress_line(submission, status), file=sys.stderr)
    if status != "Accepted":
        raise SystemExit(
            "notarization {} finished with {}; see 'notarytool log {}'".format(
                submission, status, submission
            )
        )
    write_json(args.output, {"id": submission, "status": status})


def staple(args):
    status = read_json(args.status).get("status", "")
    if status != "Accepted":
        raise SystemExit("notarization is {}; nothing to staple".format(status or "unknown"))

    shutil.copyfile(args.input, args.output)
    if args.no_staple or args.dry_run:
        return

    stapler = args.stapler or find_tool("stapler")
    for action in ["staple", "validate"]:
        _run(stapler_argv(stapler, action, args.output), "stapler " + action)


def _add_auth(parser):
    parser.add_argument("--key", default="")
    parser.add_argument("--key-id", default="")
    parser.add_argument("--issuer", default="")
    parser.add_argument("--keychain-profile", default="")


def main():
    parser = argparse.ArgumentParser()
    commands = parser.add_subparsers(dest="command", required=True)

    submit_parser = commands.add_parser("submit")
    submit_parser.add_argument("--input", required=True)
    submit_parser.add_argument("--output", required=True)
    submit_parser.add_argument("--notarytool", default="")
    submit_parser.add_argument("--dry-run", action="store_true")
    _add_auth(submit_parser)

    wait_parser = commands.add_parser("wait")
    wait_parser.add_argument("--submission", required=True)
    wait_parser.add_argument("--output", required=True)
    wait_parser.add_argument("--notarytool", default="")
    wait_parser.add_argument("--poll-interval", type=int, default=20)
    wait_parser.add_argument("--timeout", type=int, default=3600)
    wait_parser.add_argument("--dry-run", action="store_true")
    _add_auth(wait_parser)

    staple_parser = commands.add_parser("staple")
    staple_parser.add_argument("--input", required=True)
    staple_parser.add_argument("--output", required=True)
    staple_parser.add_argument("--status", required=True)
    staple_parser.add_argument("--stapler", default="")
    staple_parser.add_argument("--no-staple", action="store_true")
    staple_parser.add_argument("--dry-run", action="store_true")

    args = parser.parse_args()
    {"staple": staple, "submit": submit, "wait": wait}[args.command](args)


if __name__ == "__main__":
    main()
