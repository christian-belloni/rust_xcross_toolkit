"""Repository rule that fetches and decrypts secrets at build time.

The client (`secretctl`) decrypts locally: the server and this rule only ever
handle ciphertext. The identity key, credentials and passphrase come from
attributes or from the environment, mirroring the signing certificate setup.

Secret names may be hierarchical (`apple/profiles/<team>/<bundle>/...`); the
generated repository mirrors them as directories. With `all = True` every
secret of the team (optionally filtered by `prefix`) is exported.
"""
visibility(["//rust_xcross_toolkit/secret_store:__pkg__"])

# Generated top-level names that would collide with the repository's own files.
_RESERVED = ["BUILD.bazel", "MODULE.bazel", "REPO.bazel", "WORKSPACE", "secrets"]

def _valid_name(name):
    if name in _RESERVED:
        return False
    for segment in name.split("/"):
        if not segment or segment in (".", ".."):
            return False
        for character in segment.elems():
            if not (character.isalnum() or character in "._-"):
                return False
    return True

def _client_argv(rctx, client, command):
    argv = [client] + command
    if rctx.attr.password_path:
        argv += ["--password-path", rctx.attr.password_path]
    elif rctx.attr.password_env:
        argv += ["--password-env", rctx.attr.password_env]
    return argv

def _secret_store_repository_impl(rctx):
    # Prefer an explicit path: rctx.path() only resolves generated executables
    # reliably for files in external repositories (the prebuilt toolchain).
    client = rctx.attr.client_path or rctx.os.environ.get("SECRETCTL_PATH", "")
    if not client:
        client = str(rctx.path(rctx.attr.client))
    team = rctx.attr.team or rctx.attr.name
    identity = rctx.attr.identity or rctx.os.environ.get("SECRETCTL_KEY_PATH", "")
    credentials = rctx.attr.credentials or rctx.os.environ.get("SECRETCTL_CREDENTIALS", "")

    if not identity:
        fail("Set the identity attribute or $SECRETCTL_KEY_PATH for " + rctx.attr.name)
    if not credentials:
        fail("Set the credentials attribute or $SECRETCTL_CREDENTIALS for " + rctx.attr.name)

    common = ["--key", identity, "--credentials", credentials]

    if rctx.attr.all:
        if rctx.attr.secrets:
            fail("Use either all = True or explicit secrets, not both: " + rctx.attr.name)
        command = ["export", "--team", team, "--output-dir", str(rctx.path("."))]
        if rctx.attr.prefix:
            command += ["--prefix", rctx.attr.prefix]
        result = rctx.execute(
            _client_argv(rctx, client, command + common),
            timeout = rctx.attr.timeout,
        )
        if result.return_code != 0:
            fail("Cannot export secrets: {}{}".format(result.stdout, result.stderr))

        # The client prints one exported name per line.
        names = [line for line in result.stdout.splitlines() if line]
    else:
        names = []
        for name in sorted(rctx.attr.secrets.keys()):
            if not _valid_name(name):
                fail("Invalid secret file name: " + name)
            secret = rctx.attr.secrets[name]
            result = rctx.execute(
                _client_argv(
                    rctx,
                    client,
                    ["get", "--team", team, "--secret", secret, "--output", str(rctx.path(name))] + common,
                ),
                timeout = rctx.attr.timeout,
            )
            if result.return_code != 0:
                fail("Cannot fetch secret {}: {}{}".format(secret, result.stdout, result.stderr))
            names.append(name)

    for name in names:
        if not _valid_name(name):
            fail("Invalid secret file name: " + name)
        if not rctx.os.name.lower().startswith("windows"):
            rctx.execute(["chmod", "600", str(rctx.path(name))])

    visibility = ", ".join(["\"{}\"".format(entry) for entry in rctx.attr.visibility])
    lines = [
        "package(default_visibility = [{}])".format(visibility),
        "",
        "filegroup(",
        "    name = \"secrets\",",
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
        "ASC_TLS_ROOTS",
        "SECRETCTL_CA_CERT",
        "SECRETCTL_CREDENTIALS",
        "SECRETCTL_KEY_PATH",
        "SECRETCTL_PASSWORD",
        "SECRETCTL_PASSWORD_PATH",
        "SECRETCTL_PATH",
        "SECRETCTL_TEAM_KEY_FINGERPRINT",
        "SECRETCTL_TLS_ROOTS",
    ],
    attrs = {
        "all": attr.bool(
            doc = "Fetch every secret of the team (optionally filtered by prefix).",
        ),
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
        "prefix": attr.string(
            doc = "Only export secrets whose name starts with this prefix (with all = True).",
        ),
        "secrets": attr.string_dict(
            doc = "File name in the repository to secret name on the server.",
        ),
        "refresh": attr.string(
            doc = "Opaque value; changing it forces the repository to be refetched.",
        ),
        "team": attr.string(
            doc = "Team on the server; defaults to the repository name.",
        ),
        "visibility": attr.string_list(
            default = ["//visibility:public"],
            doc = "Visibility of the generated package and its exported files.",
        ),
        "timeout": attr.int(
            default = 600,
            doc = "Seconds to wait for each secret.",
        ),
    },
    doc = "Fetches and decrypts a team's secrets into a repository.",
)
