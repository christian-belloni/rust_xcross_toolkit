"""Verifies the structure of an iOS .ipa archive."""

import argparse
import zipfile


def verify(path):
    """Returns the .app bundle name, raising ValueError if the IPA is malformed."""
    with zipfile.ZipFile(path) as ipa:
        names = ipa.namelist()

    apps = {
        parts[1]
        for name in names
        if name.startswith("Payload/") and len(parts := name.split("/")) >= 2 and parts[1].endswith(".app")
    }
    if not apps:
        raise ValueError("no .app bundle found under Payload/")

    app = sorted(apps)[0]
    if "Payload/%s/Info.plist" % app not in names:
        raise ValueError("missing Info.plist in Payload/%s" % app)
    return app


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--ipa", required=True)
    parser.add_argument("--stamp", required=True)
    args = parser.parse_args()

    app = verify(args.ipa)
    with open(args.stamp, "w") as stamp:
        stamp.write(app + "\n")


if __name__ == "__main__":
    main()
