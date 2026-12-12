#!/usr/bin/env python3
"""Signs an MSIX package.

Uses signtool on Windows and osslsigncode elsewhere, both read from PATH. The
certificate password is read from the environment variable named by
--password-env (it is never passed as a file or on the command line).
"""

import argparse
import os
import platform
import shutil
import subprocess
import sys

from tools.msix_sign.msix_sign_lib import signer_argv


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--input", required=True)
    parser.add_argument("--output", required=True)
    parser.add_argument("--certificate", required=True)
    parser.add_argument("--password-env", default="MSIX_CERT_PASSWORD")
    parser.add_argument("--timestamp-url", default="")
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="Copy the package instead of signing (no signer needed).",
    )
    args = parser.parse_args()

    if args.dry_run:
        shutil.copyfile(args.input, args.output)
        return

    password = os.environ.get(args.password_env)
    if not password:
        sys.exit("Environment variable {} is not set".format(args.password_env))

    system = platform.system()

    # signtool signs in place; start from a copy so the input is untouched.
    if system == "Windows":
        shutil.copyfile(args.input, args.output)

    argv = signer_argv(
        system,
        args.input,
        args.output,
        args.certificate,
        password,
        args.timestamp_url,
    )
    subprocess.run(argv, check=True)


if __name__ == "__main__":
    main()
