import argparse
import os
import stat
import tempfile
import unittest

from tools.notarytool.notarize import (
    copy_writable,
    notarization_result,
    notarytool_argv,
    notarytool_info_argv,
    progress_line,
    read_json,
    resolved,
    staged_path,
    stapler_argv,
    submission_id,
    submit,
    wait,
)


class NotarizeTest(unittest.TestCase):
    def test_staged_path(self):
        self.assertEqual(staged_path("", "/work/out.pkg"), "/work/out.pkg")
        with tempfile.TemporaryDirectory() as directory:
            work = os.path.join(directory, "staple")
            self.assertEqual(staged_path(work, "/work/out.pkg"), os.path.join(work, "out.pkg"))
            self.assertTrue(os.path.isdir(work))

    def test_copy_writable(self):
        with tempfile.TemporaryDirectory() as directory:
            source = os.path.join(directory, "in.pkg")
            with open(source, "wb") as f:
                f.write(b"pkg")
            os.chmod(source, 0o444)
            destination = os.path.join(directory, "out.pkg")
            copy_writable(source, destination)
            with open(destination, "rb") as f:
                self.assertEqual(f.read(), b"pkg")
            self.assertTrue(os.stat(destination).st_mode & stat.S_IWUSR)

    def test_notarytool_argv(self):
        self.assertEqual(
            notarytool_argv("/usr/bin/notarytool", "app.pkg", "key.p8", "key-id", "issuer-id"),
            [
                "/usr/bin/notarytool", "submit", "app.pkg",
                "--key", "key.p8",
                "--key-id", "key-id",
                "--issuer", "issuer-id",
                "--output-format", "json",
            ],
        )

    def test_notarytool_argv_without_issuer(self):
        self.assertEqual(
            notarytool_argv("/usr/bin/notarytool", "app.pkg", "key.p8", "key-id", ""),
            [
                "/usr/bin/notarytool", "submit", "app.pkg",
                "--key", "key.p8",
                "--key-id", "key-id",
                "--output-format", "json",
            ],
        )

    def test_notarytool_info_argv(self):
        self.assertEqual(
            notarytool_info_argv("/usr/bin/notarytool", "submission-id", "key.p8", "key-id", "issuer-id"),
            [
                "/usr/bin/notarytool", "info", "submission-id",
                "--key", "key.p8",
                "--key-id", "key-id",
                "--issuer", "issuer-id",
                "--output-format", "json",
            ],
        )
        self.assertNotIn(
            "--issuer",
            notarytool_info_argv("/usr/bin/notarytool", "submission-id", "key.p8", "key-id", ""),
        )

    def test_notarytool_argv_keychain_profile(self):
        self.assertEqual(
            notarytool_argv("/usr/bin/notarytool", "app.pkg", "", "", "", "profile"),
            [
                "/usr/bin/notarytool", "submit", "app.pkg",
                "--keychain-profile", "profile",
                "--output-format", "json",
            ],
        )

    def test_stapler_argv(self):
        self.assertEqual(
            stapler_argv("/usr/bin/stapler", "staple", "app.pkg"),
            ["/usr/bin/stapler", "staple", "app.pkg"],
        )

    def test_result(self):
        self.assertEqual(
            notarization_result('{"status": "Accepted", "id": "abc"}'),
            ("Accepted", "abc"),
        )
        self.assertEqual(notarization_result("{}"), ("", ""))

    def test_progress_line(self):
        self.assertEqual(progress_line("abc", ""), "notarization abc: submitted")
        self.assertEqual(progress_line("abc", "In Progress"), "notarization abc: In Progress")

    @unittest.skipUnless(hasattr(os, "symlink"), "symlinks are required")
    def test_resolved_follows_symlinks(self):
        with tempfile.TemporaryDirectory() as directory:
            real = os.path.join(directory, "real.dmg")
            open(real, "w").close()
            link = os.path.join(directory, "link.dmg")
            os.symlink(real, link)
            self.assertEqual(resolved(link), os.path.realpath(real))

    def test_submission_id(self):
        self.assertEqual(
            submission_id("created Notary API submission\ncreated submission ID: abc-123\n"),
            "abc-123",
        )
        self.assertEqual(submission_id("no id here"), "")

    def _fake_rcodesign(self, directory):
        path = os.path.join(directory, "rcodesign")
        with open(path, "w") as f:
            f.write(
                "#!/usr/bin/env bash\n"
                "set -euo pipefail\n"
                "case \"$1\" in\n"
                "  encode-app-store-connect-api-key)\n"
                "    echo '{\"issuer_id\": \"$2\", \"key_id\": \"$3\"}' > \"$6\"\n"
                "    ;;\n"
                "  notary-submit)\n"
                "    echo 'created submission ID: test-id' >&2\n"
                "    ;;\n"
                "  notary-wait)\n"
                "    exit \"${WAIT_EXIT:-0}\"\n"
                "    ;;\n"
                "  notary-log)\n"
                "    echo 'rejected for testing'\n"
                "    ;;\n"
                "esac\n"
            )
        os.chmod(path, 0o755)
        return path

    def test_portable_submit(self):
        with tempfile.TemporaryDirectory() as directory:
            tool = self._fake_rcodesign(directory)
            source = os.path.join(directory, "app.pkg")
            open(source, "w").close()
            output = os.path.join(directory, "submission.json")
            submit(argparse.Namespace(
                mode="rcodesign",
                dry_run=False,
                input=source,
                output=output,
                key="/key.p8",
                key_id="KEY",
                issuer="ISSUER",
                keychain_profile="",
                rcodesign=tool,
            ))
            self.assertEqual(read_json(output), {"id": "test-id", "status": "In Progress"})

    def test_portable_wait(self):
        with tempfile.TemporaryDirectory() as directory:
            tool = self._fake_rcodesign(directory)
            submission = os.path.join(directory, "submission.json")
            with open(submission, "w") as f:
                f.write('{"id": "test-id", "status": "In Progress"}\n')
            output = os.path.join(directory, "status.json")
            args = argparse.Namespace(
                mode="rcodesign",
                dry_run=False,
                submission=submission,
                output=output,
                key="/key.p8",
                key_id="KEY",
                issuer="ISSUER",
                keychain_profile="",
                rcodesign=tool,
                timeout=60,
            )
            wait(args)
            self.assertEqual(read_json(output), {"id": "test-id", "status": "Accepted"})

            os.environ["WAIT_EXIT"] = "1"
            try:
                with self.assertRaises(SystemExit):
                    wait(args)
            finally:
                del os.environ["WAIT_EXIT"]


if __name__ == "__main__":
    unittest.main()
