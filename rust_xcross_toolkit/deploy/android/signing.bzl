"""Android signing configuration and rules."""

load("//rust_xcross_toolkit/deploy:providers.bzl", "AppPackageInfo", "SigningInfo")
load(":toolchain.bzl", "ANDROID_PACKAGING_TOOLCHAIN_TYPE")

def _android_signing_config_impl(ctx):
    return [SigningInfo(
        certificate = ctx.file.keystore,
        extra = {
            "key_alias": ctx.attr.key_alias,
            "key_password_env": ctx.attr.key_password_env,
        },
        identity = ctx.attr.key_alias,
        password_env = ctx.attr.password_env,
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
        "keystore": attr.label(
            allow_single_file = True,
            doc = "Keystore (PKCS#12 or JKS).",
            mandatory = True,
        ),
        "password_env": attr.string(
            default = "ANDROID_KEYSTORE_PASSWORD",
            doc = "Environment variable holding the keystore password. Pass it with --action_env.",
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
        sign_args.add("--ks-pass", "env:" + signing.password_env)
        sign_args.add("--key-pass", "env:" + key_password_env)
        if key_alias:
            sign_args.add("--ks-key-alias", key_alias)
        sign_args.add("--out", out)
        sign_args.add(aligned)
        ctx.actions.run(
            inputs = [aligned, signing.certificate],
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
        sign_args.add("--storepass-env", signing.password_env)
        if signing.extra.get("key_password_env"):
            sign_args.add("--keypass-env", signing.extra["key_password_env"])
        if key_alias:
            sign_args.add("--alias", key_alias)
        ctx.actions.run(
            inputs = [package.artifact, signing.certificate],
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

    return [
        DefaultInfo(files = depset([out])),
        AppPackageInfo(artifact = out, metadata = metadata, platform = "android"),
    ]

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
