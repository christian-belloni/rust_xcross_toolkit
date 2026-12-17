"""Portable rcodesign backend (runs on any host)."""

import sys

from tools.codesign.codesign import main

if __name__ == "__main__":
    sys.exit(main(default_mode="rcodesign"))
