"""Native notarization backend (macOS execution only)."""

import sys

from tools.notarytool.notarize import main

if __name__ == "__main__":
    sys.exit(main(default_mode="native"))
