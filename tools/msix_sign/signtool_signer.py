#!/usr/bin/env python3
"""Optional signtool-backed MSIX signer.

Non-hermetic: requires signtool on PATH (Windows SDK). Prefer the default
jsign-based signer unless you specifically need OS-trusted signing.
"""

import argparse
import os
import shutil
import subprocess


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--input", required=True)
    parser.add_argument("--output", required=True)
    parser.add_argument("--certificate", required=True)
    parser.add_argument("--password-env", default="MSIX_CERT_PASSWORD")
    parser.add_argument("--timestamp-url", default="")
    args = parser.parse_args()

    password = os.environ.get(args.password_env, "") if args.password_env else ""

    # signtool signs in place, so sign a copy at the declared output path.
    shutil.copyfile(args.input, args.output)

    argv = ["signtool", "sign", "/fd", "SHA256", "/f", args.certificate, "/p", password]
    if args.timestamp_url:
        argv += ["/td", "SHA256", "/tr", args.timestamp_url]
    argv.append(args.output)

    subprocess.run(argv, check=True)


if __name__ == "__main__":
    main()
