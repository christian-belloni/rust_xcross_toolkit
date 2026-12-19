"""Repository rule that fetches and decrypts secrets at build time.

The client (`secretctl`) decrypts locally: the server and this rule only ever
handle ciphertext. The identity key, credentials and passphrase come from
attributes or from the environment, mirroring the signing certificate setup.
"""

def _secret_store_repository_impl(rctx):
    # Prefer an explicit path: rctx.path() only resolves generated executables
    # reliably for files in external repositories (the prebuilt toolchain).
    client = rctx.attr.client_path or rctx.os.environ.get("SECRETCTL_PATH", "")
    if not client:
        client = str(rctx.path(rctx.attr.client))
    team = rctx.attr.team or rctx.attr.name
    identity = rctx.attr.identity or rctx.os.environ.get("SECRETCTL_KEY_PATH", "")
    credentials = rctx.attr.credentials or rctx.os.environ.get("SECRETCTL_CREDENTIALS", "")
    password_path = rctx.attr.password_path or rctx.os.environ.get("SECRETCTL_PASSWORD_PATH", "")
    password_env = rctx.attr.password_env

    if not identity:
        fail("Set the identity attribute or $SECRETCTL_KEY_PATH for " + rctx.attr.name)
    if not credentials:
        fail("Set the credentials attribute or $SECRETCTL_CREDENTIALS for " + rctx.attr.name)

    names = []
    for name in sorted(rctx.attr.secrets.keys()):
        if name in ("", ".", "..") or "/" in name or "\\" in name:
            fail("Secret file names must be plain file names: " + name)
        secret = rctx.attr.secrets[name]
        argv = [
            client,
            "get",
            "--team", team,
            "--secret", secret,
            "--output", str(rctx.path(name)),
            "--key", identity,
            "--credentials", credentials,
        ]
        if password_path:
            argv += ["--password-path", password_path]
        elif password_env:
            argv += ["--password-env", password_env]

        result = rctx.execute(argv, timeout = rctx.attr.timeout)
        if result.return_code != 0:
            fail("Cannot fetch secret {}: {}{}".format(secret, result.stdout, result.stderr))
        if not rctx.os.name.lower().startswith("windows"):
            rctx.execute(["chmod", "600", str(rctx.path(name))])
        names.append(name)

    lines = [
        "package(default_visibility = [\"//visibility:public\"])",
        "",
        "filegroup(",
        "    name = \"all\",",
        "    srcs = [{}],".format(", ".join(["\"{}\"".format(name) for name in names])),
        ")",
        "",
    ]
    for name in names:
        lines.append("exports_files([\"{}\"])".format(name))
    rctx.file("BUILD.bazel", "\n".join(lines) + "\n")

secret_store_repository = repository_rule(
    implementation = _secret_store_repository_impl,
    environ = [
        "SECRETCTL_CREDENTIALS",
        "SECRETCTL_PATH",
        "SECRETCTL_KEY_PATH",
        "SECRETCTL_PASSWORD",
        "SECRETCTL_PASSWORD_PATH",
    ],
    attrs = {
        "client": attr.label(
            doc = "The secretctl executable (prebuilt toolchain by default).",
            executable = True,
            cfg = "exec",
        ),
        "client_path": attr.string(
            doc = "Path to a secretctl executable; overrides the client label. Defaults to $SECRETCTL_PATH.",
        ),
        "credentials": attr.string(
            doc = "Credentials file; defaults to $SECRETCTL_CREDENTIALS.",
        ),
        "identity": attr.string(
            doc = "Identity key file; defaults to $SECRETCTL_KEY_PATH.",
        ),
        "password_env": attr.string(
            default = "SECRETCTL_PASSWORD",
            doc = "Environment variable holding the identity passphrase.",
        ),
        "password_path": attr.string(
            doc = "File holding the identity passphrase (preferred).",
        ),
        "secrets": attr.string_dict(
            doc = "File name in the repository to secret name on the server.",
        ),
        "team": attr.string(
            doc = "Team on the server; defaults to the repository name.",
        ),
        "timeout": attr.int(
            default = 600,
            doc = "Seconds to wait for each secret.",
        ),
    },
    doc = "Fetches and decrypts a team's secrets into a repository.",
)
