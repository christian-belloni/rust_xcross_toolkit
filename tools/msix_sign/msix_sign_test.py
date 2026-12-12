import unittest

from tools.msix_sign.msix_sign_lib import signer_argv


class SignerArgvTest(unittest.TestCase):
    def test_windows(self):
        self.assertEqual(
            signer_argv("Windows", "in.msix", "out.msix", "cert.pfx", "secret", ""),
            [
                "signtool", "sign", "/fd", "SHA256", "/f", "cert.pfx",
                "/p", "secret", "out.msix",
            ],
        )

    def test_windows_timestamp(self):
        self.assertEqual(
            signer_argv("Windows", "in.msix", "out.msix", "cert.pfx", "secret", "http://ts"),
            [
                "signtool", "sign", "/fd", "SHA256", "/f", "cert.pfx",
                "/p", "secret", "/td", "SHA256", "/tr", "http://ts", "out.msix",
            ],
        )

    def test_unix(self):
        self.assertEqual(
            signer_argv("Darwin", "in.msix", "out.msix", "cert.pfx", "secret", ""),
            [
                "osslsigncode", "sign", "-pkcs12", "cert.pfx",
                "-pass", "secret", "-in", "in.msix", "-out", "out.msix",
            ],
        )

    def test_unix_timestamp(self):
        self.assertEqual(
            signer_argv("Linux", "in.msix", "out.msix", "cert.pfx", "secret", "http://ts"),
            [
                "osslsigncode", "sign", "-pkcs12", "cert.pfx",
                "-pass", "secret", "-ts", "http://ts", "-in", "in.msix", "-out", "out.msix",
            ],
        )


if __name__ == "__main__":
    unittest.main()
