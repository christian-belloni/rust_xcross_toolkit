"""Native codesign backend (macOS execution only)."""

import sys

from tools.codesign.codesign import main

if __name__ == "__main__":
    sys.exit(main(default_mode="native"))
