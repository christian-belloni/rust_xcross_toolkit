"""Module extension for build-time secrets.

Usage in the root MODULE.bazel:

```starlark
secrets = use_extension("@rust_xcross_toolkit//rust_xcross_toolkit/secret_store:extensions.bzl", "secrets")
secrets.team(name = "app_secrets", team = "my_team")
secrets.secret(repo = "app_secrets", name = "apple_cert.p12", secret = "apple_cert")
use_repo(secrets, "app_secrets")
```

The generated repository contains the decrypted files and an `all` filegroup.
The identity key, credentials and passphrase are read from the environment
(`SECRETCTL_KEY_PATH`, `SECRETCTL_CREDENTIALS`, `SECRETCTL_PASSWORD` or
`SECRETCTL_PASSWORD_PATH`) unless given as attributes.
"""

load("//rust_xcross_toolkit/secret_store/private:repository.bzl", "secret_store_repository")

_team_tag = tag_class(
    attrs = {
        "name": attr.string(
            mandatory = True,
            doc = "Repository name to generate.",
        ),
        "team": attr.string(
            doc = "Team on the server; defaults to the repository name.",
        ),
        "client": attr.label(
            default = Label("@secretctl_toolchain//:secretctl"),
            doc = "The secretctl executable.",
        ),
        "client_path": attr.string(
            doc = "Path to a secretctl executable; overrides the client label. Defaults to $SECRETCTL_PATH.",
        ),
        "all": attr.bool(
            default = False,
            doc = "Fetch every secret of the team instead of an explicit list.",
        ),
        "credentials": attr.string(
            doc = "Credentials file; defaults to $SECRETCTL_CREDENTIALS.",
        ),
        "identity": attr.string(
            doc = "Identity key file; defaults to $SECRETCTL_KEY_PATH.",
        ),
        "prefix": attr.string(
            doc = "Only export secrets whose name starts with this prefix (with all = True).",
        ),
        "refresh": attr.string(
            doc = "Opaque value; change it to force a refetch after rotating secrets.",
        ),
        "secrets": attr.string_dict(
            doc = "File name in the repository to secret name on the server.",
        ),
        "password_env": attr.string(
            default = "SECRETCTL_PASSWORD",
            doc = "Environment variable holding the identity passphrase.",
        ),
        "password_path": attr.string(
            doc = "File holding the identity passphrase (preferred).",
        ),
        "timeout": attr.int(
            default = 600,
            doc = "Seconds to wait for each secret.",
        ),
        "visibility": attr.string_list(
            default = ["//visibility:public"],
            doc = "Visibility of the generated package and its exported files.",
        ),
    },
    doc = "Declares a repository holding a team's secrets.",
)

_secret_tag = tag_class(
    attrs = {
        "repo": attr.string(
            mandatory = True,
            doc = "The team tag name whose repository receives the file.",
        ),
        "name": attr.string(
            mandatory = True,
            doc = "File name in the generated repository.",
        ),
        "secret": attr.string(
            mandatory = True,
            doc = "Secret name on the server.",
        ),
    },
    doc = "Adds a secret to a team repository.",
)

def _secrets_extension_impl(mctx):
    for module in mctx.modules:
        secrets = {}
        for tag in module.tags.secret:
            secrets.setdefault(tag.repo, {})[tag.name] = tag.secret
        for tag in module.tags.team:
            declared = dict(secrets.get(tag.name, {}))
            declared.update(tag.secrets)
            secret_store_repository(
                name = tag.name,
                all = tag.all,
                client = tag.client,
                client_path = tag.client_path,
                credentials = tag.credentials,
                identity = tag.identity,
                password_env = tag.password_env,
                password_path = tag.password_path,
                prefix = tag.prefix,
                refresh = tag.refresh,
                secrets = declared,
                team = tag.team,
                timeout = tag.timeout,
                visibility = tag.visibility,
            )

secrets = module_extension(
    implementation = _secrets_extension_impl,
    tag_classes = {
        "secret": _secret_tag,
        "team": _team_tag,
    },
    doc = "Fetches and decrypts secrets from the secret store at build time.",
)
