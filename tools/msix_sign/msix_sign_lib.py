"""Command construction for the MSIX signer."""


def signer_argv(system, input_path, output_path, certificate, password, timestamp_url):
    """Returns the signer command line for `system`.

    Args:
        system: `platform.system()` value.
        input_path: Package to sign.
        output_path: Signed package output.
        certificate: Certificate path.
        password: Certificate password.
        timestamp_url: RFC3161 timestamp server, or empty.
    """
    if system == "Windows":
        argv = ["signtool", "sign", "/fd", "SHA256", "/f", certificate, "/p", password]
        if timestamp_url:
            argv += ["/td", "SHA256", "/tr", timestamp_url]
        return argv + [output_path]

    argv = ["osslsigncode", "sign", "-pkcs12", certificate, "-pass", password]
    if timestamp_url:
        argv += ["-ts", timestamp_url]
    return argv + ["-in", input_path, "-out", output_path]
