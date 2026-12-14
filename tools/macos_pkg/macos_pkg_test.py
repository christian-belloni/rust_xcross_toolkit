import unittest

from tools.macos_pkg.macos_pkg import find_app


class FindAppTest(unittest.TestCase):
    def test_found(self):
        self.assertEqual(find_app(["Hello.app/Contents/Info.plist"]), "Hello.app")

    def test_missing(self):
        with self.assertRaises(ValueError):
            find_app(["readme.txt"])


if __name__ == "__main__":
    unittest.main()
