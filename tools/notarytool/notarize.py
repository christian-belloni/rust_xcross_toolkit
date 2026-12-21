#!/usr/bin/env python3
"""Notarizes a macOS package, in separate steps.

Subcommands:
  submit  uploads the artifact and records the submission id
  wait    polls the submission until it leaves "In Progress"
  staple  attaches the ticket to the artifact (or copies it)

The mode is fixed by the launcher: `native` uses Apple's notarytool and
stapler (macOS only), `portable` uses rcodesign (any host).
"""

import argparse
import json
import os
import re
import shutil
import stat
import subprocess
import sys
import tempfile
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


def find_rcodesign():
    """Returns the rcodesign binary from the runfiles tree or $RCODESIGN."""
    override = os.environ.get("RCODESIGN")
    if override:
        return override
    try:
        from python.runfiles import runfiles
    except ImportError:
        runfiles = None
    if runfiles:
        resolver = runfiles.Create()
        for name in ["bin/rcodesign", "bin/rcodesign.exe"]:
            location = resolver.Rlocation("rcodesign/" + name)
            if location and os.path.exists(location):
                return location
    raise SystemExit("cannot locate the rcodesign binary; set $RCODESIGN")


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


def submission_id(output):
    """Returns the submission id rcodesign logs after uploading."""
    match = re.search(r"submission ID:\s*(\S+)", output)
    return match.group(1) if match else ""


def read_json(path):
    with open(path) as f:
        return json.load(f)


def write_json(path, value):
    with open(path, "w") as f:
        json.dump(value, f, indent=2, sort_keys=True)
        f.write("\n")


def copy_writable(source, destination):
    """Copies an artifact, making the copy writable.

    Bazel outputs can be read-only, but rcodesign rewrites the artifact in
    place when it staples the ticket.
    """
    shutil.copyfile(source, destination)
    os.chmod(destination, os.stat(destination).st_mode | stat.S_IWUSR)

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


def _rcodesign(args):
    return args.rcodesign or find_rcodesign()


def _rcodesign_key(args, work):
    """Writes the App Store Connect API key JSON rcodesign expects."""
    if args.keychain_profile:
        raise SystemExit("--keychain-profile needs the native backend")
    if not args.key:
        raise SystemExit("--key is required")
    if not args.key_id:
        raise SystemExit("--key-id is required for portable notarization")
    if not args.issuer:
        # rcodesign always sends an iss claim; Apple rejects it when empty, so
        # individual App Store Connect keys cannot authenticate this way.
        print(
            "warning: no --issuer: rcodesign sends an empty iss claim, which "
            "Apple rejects for individual App Store Connect keys; use the "
            "native notarytool backend for those",
            file=sys.stderr,
        )
    path = os.path.join(work, "api-key.json")
    subprocess.run(
        [
            _rcodesign(args),
            "encode-app-store-connect-api-key",
            args.issuer,
            args.key_id,
            os.path.abspath(args.key),
            "--output-path", path,
        ],
        check=True,
    )
    return path


def submit(args):
    if args.dry_run:
        write_json(args.output, {"id": "dry-run", "status": "In Progress"})
        return

    if args.mode == "rcodesign":
        with tempfile.TemporaryDirectory() as work:
            key = _rcodesign_key(args, work)
            result = subprocess.run(
                [_rcodesign(args), "notary-submit", resolved(args.input), "--api-key-file", key],
                capture_output=True,
                text=True,
            )
        output = result.stdout + result.stderr
        if result.returncode != 0:
            raise SystemExit("rcodesign notary-submit failed:\n" + output)
        identifier = submission_id(output)
        if not identifier:
            raise SystemExit("rcodesign returned no submission id:\n" + output)
        write_json(args.output, {"id": identifier, "status": "In Progress"})
        return

    key, key_id, issuer, profile = _auth_from(args)
    notarytool = args.notarytool or find_tool("notarytool")
    status, identifier = notarization_result(
        _run(
            notarytool_argv(notarytool, resolved(args.input), key, key_id, issuer, profile),
            "notarytool",
        )
    )
    if not identifier:
        raise SystemExit("notarytool returned no submission id")
    write_json(args.output, {"id": identifier, "status": status})


def wait(args):
    submission = read_json(args.submission).get("id", "")
    if not submission:
        raise SystemExit("{} has no submission id".format(args.submission))

    if args.dry_run:
        write_json(args.output, {"id": submission, "status": "Accepted"})
        return

    if args.mode == "rcodesign":
        with tempfile.TemporaryDirectory() as work:
            key = _rcodesign_key(args, work)
            result = subprocess.run(
                [
                    _rcodesign(args), "notary-wait", submission,
                    "--api-key-file", key,
                    "--max-wait-seconds", str(args.timeout),
                ],
                capture_output=True,
                text=True,
            )
            if result.returncode != 0:
                log = subprocess.run(
                    [_rcodesign(args), "notary-log", submission, "--api-key-file", key],
                    capture_output=True,
                    text=True,
                )
                raise SystemExit(
                    "notarization {} was not accepted:\n{}\n{}".format(
                        submission, result.stdout + result.stderr, log.stdout + log.stderr
                    )
                )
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


def staged_path(work_dir, output):
    """Returns where the stapler works: a declared directory when given."""
    if not work_dir:
        return output
    os.makedirs(work_dir, exist_ok=True)
    return os.path.join(work_dir, os.path.basename(output))

def staple(args):
    status = read_json(args.status).get("status", "")
    if status != "Accepted":
        raise SystemExit("notarization is {}; nothing to staple".format(status or "unknown"))

    copy_writable(args.input, args.output)
    # The declared work directory (when given) is writable in the sandbox, so
    # rcodesign can create sibling files there instead of in the output tree.
    staged = staged_path(args.work_dir, args.output)
    if args.no_staple or args.dry_run:
        return

    if args.mode == "rcodesign":
        if staged != args.output:
            copy_writable(args.output, staged)
        subprocess.run([_rcodesign(args), "staple", staged], check=True)
        if staged != args.output:
            copy_writable(staged, args.output)
            os.remove(staged)
        return

    stapler = args.stapler or find_tool("stapler")
    for action in ["staple", "validate"]:
        _run(stapler_argv(stapler, action, args.output), "stapler " + action)


def _add_auth(parser):
    parser.add_argument("--key", default="")
    parser.add_argument("--key-id", default="")
    parser.add_argument("--issuer", default="")
    parser.add_argument("--keychain-profile", default="")


def main(default_mode=None, argv=None):
    parser = argparse.ArgumentParser()
    parser.add_argument("--mode", choices=["native", "rcodesign"], default=default_mode)
    commands = parser.add_subparsers(dest="command", required=True)

    submit_parser = commands.add_parser("submit")
    submit_parser.add_argument("--input", required=True)
    submit_parser.add_argument("--output", required=True)
    submit_parser.add_argument("--notarytool", default="")
    submit_parser.add_argument("--rcodesign", default="")
    submit_parser.add_argument("--dry-run", action="store_true")
    _add_auth(submit_parser)

    wait_parser = commands.add_parser("wait")
    wait_parser.add_argument("--submission", required=True)
    wait_parser.add_argument("--output", required=True)
    wait_parser.add_argument("--notarytool", default="")
    wait_parser.add_argument("--rcodesign", default="")
    wait_parser.add_argument("--poll-interval", type=int, default=20)
    wait_parser.add_argument("--timeout", type=int, default=3600)
    wait_parser.add_argument("--dry-run", action="store_true")
    _add_auth(wait_parser)

    staple_parser = commands.add_parser("staple")
    staple_parser.add_argument("--input", required=True)
    staple_parser.add_argument("--output", required=True)
    staple_parser.add_argument("--status", required=True)
    staple_parser.add_argument("--stapler", default="")
    staple_parser.add_argument("--rcodesign", default="")
    staple_parser.add_argument("--work-dir", default="")
    staple_parser.add_argument("--no-staple", action="store_true")
    staple_parser.add_argument("--dry-run", action="store_true")

    args = parser.parse_args(argv)
    if not args.mode:
        parser.error("--mode is required")
    {"staple": staple, "submit": submit, "wait": wait}[args.command](args)


if __name__ == "__main__":
    main()
