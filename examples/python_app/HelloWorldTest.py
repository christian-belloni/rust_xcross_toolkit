import os
import sys
import unittest

# The UniFFI module and its native library are staged next to this test.
sys.path.insert(
    0,
    os.path.join(os.path.dirname(os.path.abspath(__file__)), "hello_world_python_module"),
)

import hello_world_python


class HelloWorldTest(unittest.TestCase):
    def test_add(self):
        self.assertEqual(hello_world_python.add(2, 3), 5)


if __name__ == "__main__":
    unittest.main()
