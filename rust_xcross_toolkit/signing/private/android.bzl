"""Android signing configuration and rules."""

load("//rust_xcross_toolkit/packaging:providers.bzl", "AppMetadataInfo", "AppPackageInfo")
load("//rust_xcross_toolkit/signing:providers.bzl", "SigningInfo")
load("//toolchains:packaging_toolchain.bzl", "ANDROID_PACKAGING_TOOLCHAIN_TYPE")

visibility([
    "//docs:__pkg__",
    "//rust_xcross_toolkit/signing:__pkg__",
])

def _android_signing_config_impl(ctx):
    return [SigningInfo(
        certificate = ctx.file.keystore,
        extra = {
            "key_alias": ctx.attr.key_alias,
            "key_password_env": ctx.attr.key_password_env,
            "key_password_file": ctx.file.key_password_file,
            "key_password_path": ctx.attr.key_password_path,
            "password_file": ctx.file.password_file,
        },
        identity = ctx.attr.key_alias,
        password_env = ctx.attr.password_env,
        password_path = ctx.attr.password_path,
        platform = "android",
        timestamp_url = "",
    )]

android_signing_config = rule(
    implementation = _android_signing_config_impl,
    attrs = {
        "key_alias": attr.string(
            doc = "Key alias; the first key entry is used when empty.",
        ),
        "key_password_env": attr.string(
            doc = "Environment variable for the key password; defaults to the store password.",
        ),
        "key_password_file": attr.label(
            allow_single_file = True,
            doc = "File containing the key password; overrides key_password_env.",
        ),
        "key_password_path": attr.string(
            doc = "Path to a key password file read at execution time (not an input).",
        ),
        "keystore": attr.label(
            allow_single_file = True,
            doc = "Keystore (PKCS#12 or JKS).",
            mandatory = True,
        ),
        "password_env": attr.string(
            default = "ANDROID_KEYSTORE_PASSWORD",
            doc = "Environment variable holding the keystore password. Pass it with --action_env.",
        ),
        "password_file": attr.label(
            allow_single_file = True,
            doc = "File containing the keystore password; overrides password_env.",
        ),
        "password_path": attr.string(
            doc = "Path to a keystore password file read at execution time (not an input).",
        ),
    },
    doc = "Declares Android signing credentials.",
)

def _sign_android_impl(ctx):
    package = ctx.attr.package[AppPackageInfo]
    signing = ctx.attr.signing[SigningInfo]
    toolchain = ctx.toolchains[ANDROID_PACKAGING_TOOLCHAIN_TYPE]
    kind = package.metadata.get("artifact_kind")

    # Keystores and passwords must not reach a remote or disk cache.
    execution_requirements = {
        "no-cache": "1",
        "no-remote": "1",
    }

    key_password_env = signing.extra.get("key_password_env") or signing.password_env
    key_alias = signing.extra.get("key_alias")

    password_file = signing.extra.get("password_file")
    key_password_file = signing.extra.get("key_password_file") or password_file
    password_path = signing.password_path
    key_password_path = signing.extra.get("key_password_path") or password_path
    password_files = []
    if signing.password_file:
        password_files.append(signing.password_file)
    if password_file:
        password_files.append(password_file)
    if key_password_file and key_password_file != password_file:
        password_files.append(key_password_file)

    if kind == "apk":
        if not toolchain.apksigner or not toolchain.zipalign:
            fail("Signing an APK requires apksigner and zipalign in the android packaging toolchain")
        aligned = ctx.actions.declare_file(ctx.label.name + ".aligned.apk")
        out = ctx.actions.declare_file(ctx.label.name + ".apk")

        align_args = ctx.actions.args()
        align_args.add("-p")
        align_args.add("-f")
        align_args.add("4")
        align_args.add(package.artifact)
        align_args.add(aligned)
        ctx.actions.run(
            inputs = [package.artifact],
            executable = toolchain.zipalign,
            arguments = [align_args],
            outputs = [aligned],
            mnemonic = "ZipAlign",
            progress_message = "Aligning APK for %{label}",
        )

        sign_args = ctx.actions.args()
        sign_args.add("sign")
        sign_args.add("--ks", signing.certificate)
        if password_path:
            sign_args.add("--ks-pass", "file:" + password_path)
        elif password_file:
            sign_args.add("--ks-pass", "file:" + password_file.path)
        else:
            sign_args.add("--ks-pass", "env:" + signing.password_env)

        # apksigner reads a password file once per option, so only pass a
        # distinct key password; otherwise it defaults to the store password.
        if key_password_path and key_password_path != password_path:
            sign_args.add("--key-pass", "file:" + key_password_path)
        elif not password_path and key_password_file and key_password_file != password_file:
            sign_args.add("--key-pass", "file:" + key_password_file.path)
        elif not password_path and not key_password_file:
            sign_args.add("--key-pass", "env:" + key_password_env)
        if key_alias:
            sign_args.add("--ks-key-alias", key_alias)
        sign_args.add("--out", out)
        sign_args.add(aligned)
        ctx.actions.run(
            inputs = [aligned, signing.certificate] + password_files,
            executable = toolchain.apksigner,
            arguments = [sign_args],
            outputs = [out],
            mnemonic = "ApkSign",
            execution_requirements = execution_requirements,
            progress_message = "Signing APK for %{label}",
            use_default_shell_env = True,
        )
    elif kind == "aab":
        out = ctx.actions.declare_file(ctx.label.name + ".aab")

        sign_args = ctx.actions.args()
        sign_args.add("--input", package.artifact)
        sign_args.add("--output", out)
        sign_args.add("--keystore", signing.certificate)
        if password_path:
            sign_args.add("--storepass-path", password_path)
        elif password_file:
            sign_args.add("--storepass-file", password_file)
        else:
            sign_args.add("--storepass-env", signing.password_env)
        if key_password_path:
            sign_args.add("--keypass-path", key_password_path)
        elif key_password_file:
            sign_args.add("--keypass-file", key_password_file)
        elif signing.extra.get("key_password_env"):
            sign_args.add("--keypass-env", signing.extra["key_password_env"])
        if key_alias:
            sign_args.add("--alias", key_alias)
        ctx.actions.run(
            inputs = [package.artifact, signing.certificate] + password_files,
            executable = toolchain.aab_sign,
            arguments = [sign_args],
            outputs = [out],
            mnemonic = "AabSign",
            execution_requirements = execution_requirements,
            progress_message = "Signing AAB for %{label}",
            use_default_shell_env = True,
        )
    else:
        fail("Cannot sign %s: unknown artifact kind %s" % (package.artifact, kind))

    metadata = dict(package.metadata)
    metadata["signed"] = True

    providers = [
        DefaultInfo(files = depset([out])),
        AppPackageInfo(artifact = out, metadata = metadata, platform = "android"),
    ]
    if AppMetadataInfo in ctx.attr.package:
        providers.append(ctx.attr.package[AppMetadataInfo])
    return providers

sign_android = rule(
    implementation = _sign_android_impl,
    attrs = {
        "package": attr.label(
            doc = "Package to sign.",
            mandatory = True,
            providers = [AppPackageInfo],
        ),
        "signing": attr.label(
            doc = "Signing credentials.",
            mandatory = True,
            providers = [SigningInfo],
        ),
    },
    doc = "Signs an APK with apksigner or an AAB with the JDK JarSigner.",
    toolchains = [ANDROID_PACKAGING_TOOLCHAIN_TYPE],
)
