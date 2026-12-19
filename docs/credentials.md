# Credentials

Every credential enters a build through an **environment variable** or a **file
label**; nothing is committed. This page lists each provider, the rules that
consume it, and how to obtain the credential.

| Credential | Provider | Consumed by | Secret source |
| :-- | :-- | :-- | :-- |
| MSIX / macOS installer certificate | `SigningInfo` (`signing_config`) | `sign_msix`, `macos_pkg` | file from `$SIGNING_CERTIFICATE_PATH` |
| Certificate password | `SigningInfo.password_env` / `password_path` | `sign_msix`, `macos_pkg` | `--action_env` or password file |
| Android keystore | `SigningInfo` (`android_signing_config`) | `sign_android` | file label |
| Android passwords | `SigningInfo.password_env` / `password_path` / `key_password_env` / `key_password_path` | `sign_android` | `--action_env` or password file |
| App Store Connect API key | `StoreCredentialsInfo` (`appstore_credentials`) | `notarize`, `appstore_upload` | file + ids |
| Google Play service account | `StoreCredentialsInfo` (`play_credentials`) | `play_upload` | file label |
| Microsoft Entra application | `StoreCredentialsInfo` (`microsoft_store_credentials`) | `microsoft_store_upload` | credentials JSON |

General rules:

- Passwords come from environment variables named by `password_env` or from a
  file read at execution time (`password_path`, preferred: the file is never an
  action input). Rules never put them in argv or files.
- For environment-based passwords, pass them to actions with
  `--action_env=NAME` and export them in the shell.
- Signing and upload actions are `no-cache`/`no-remote`, so certificates never
  reach a cache.

## MSIX / macOS installer certificate

Consumed by `sign_msix` and by `macos_pkg(signing = ...)`.

**What you need:** a PKCS#12 (`.pfx`/`.p12`) certificate and its password.

**Microsoft Store distribution:** the Store re-signs your submission, so you
don't need a signing certificate to upload. You do need one matching the
manifest publisher to *sideload* the package locally.

**Self-signed (development, testing):**

Windows PowerShell:
```powershell
New-SelfSignedCertificate -Type Custom -Subject "CN=Example" `
  -KeyUsage DigitalSignature -FriendlyName "MSIX dev" `
  -CertStoreLocation "Cert:\CurrentUser\My" `
  -TextExtension @("2.5.29.37={text}1.3.6.1.5.5.7.3.3", "2.5.29.19={text}")
$password = ConvertTo-SecureString -String "change-me" -Force -AsPlainText
Export-PfxCertificate -Cert "Cert:\CurrentUser\My\<thumbprint>" -FilePath cert.pfx -Password $password
```

Any host with OpenSSL:
```sh
openssl req -x509 -newkey rsa:2048 -keyout key.pem -out cert.pem -days 3650 -nodes -subj "/CN=Example"
openssl pkcs12 -export -out cert.pfx -inkey key.pem -in cert.pem -passout pass:change-me
```

Trust the certificate on the target machine (import into *Trusted People* or
*Trusted Root*) or the MSIX will not install.

**Enterprise:** use a certificate issued by your organization's PKI; its
subject must match the package publisher (`publisher` attribute).

**Wiring:**
```starlark
signing = use_extension("@rust_xcross_toolkit//rust_xcross_toolkit/signing:extensions.bzl", "signing")
signing.certificate(name = "signing_certificate")
use_repo(signing, "signing_certificate")

load("@rust_xcross_toolkit//rust_xcross_toolkit/signing:config.bzl", "signing_config")
load("@rust_xcross_toolkit//rust_xcross_toolkit/signing:windows.bzl", "sign_msix")

signing_config(
    name = "signing",
    certificate = "@signing_certificate//:certificate.pfx",
    password_env = "SIGNING_CERT_PASSWORD",
    timestamp_url = "http://timestamp.digicert.com",  # optional
)

sign_msix(name = "app_signed", package = ":app_msix", signing = ":signing")
```
```sh
export SIGNING_CERTIFICATE_PATH=/secure/cert.pfx
export SIGNING_CERT_PASSWORD=change-me
bazel build //:app_signed --action_env=SIGNING_CERT_PASSWORD
```

> The legacy variable name `MSIX_CERTIFICATE_PATH` is still honored.

For Apple signing (`macos_pkg(signing = ...)`) you can keep the identity in your
keychain and skip the certificate file entirely:

```starlark
signing_config(
    name = "signing",
    identity = "Developer ID Installer: Example Corp (TEAMID1234)",
    keychain = "login.keychain-db",  # optional, defaults to the search list
)
```

> The `signing` extension is generic: despite the variable name, it can expose
> any certificate file (for example an Android keystore).

## Android keystore

Consumed by `sign_android` (APK via `apksigner`, AAB via the JDK signer).

**Generate an upload key:**
```sh
keytool -genkeypair -v -keystore upload.keystore -alias upload \
  -keyalg RSA -keysize 2048 -validity 10000 -storetype PKCS12
```

**Play App Signing (recommended):** Google holds the app signing key; you keep
the *upload key*. In the Play Console open your app, then
*Setup → App signing*, and register/upload your key. If you lose it, use the
"request upload key reset" flow.

**Wiring:**
```starlark
load("@rust_xcross_toolkit//rust_xcross_toolkit/signing:android.bzl", "android_signing_config", "sign_android")

android_signing_config(
    name = "android_signing",
    keystore = "//ci:upload.keystore",   # injected in CI, never committed
    key_alias = "upload",
    password_env = "ANDROID_KEYSTORE_PASSWORD",
    key_password_env = "ANDROID_KEY_PASSWORD",
)

sign_android(name = "app_signed", package = ":app_package", signing = ":android_signing")
```
```sh
bazel build //:app_signed \
  --action_env=ANDROID_KEYSTORE_PASSWORD \
  --action_env=ANDROID_KEY_PASSWORD
```

## Google Play service account

Consumed by `play_upload` / `store_upload(store = "play")`.

1. In the [Google Cloud Console](https://console.cloud.google.com) create (or
   pick) a project.
2. Enable the **Google Play Android Developer API** for it.
3. *IAM & Admin → Service Accounts → Create service account*; then
   *Keys → Add key → JSON* and download the file.
4. In the [Play Console](https://play.google.com/console): *Users and
   permissions → Invite new users*, paste the service account email
   (`...@....iam.gserviceaccount.com`) and grant app-level permissions such as
   *Release to testing tracks* / *Manage testing tracks*.

```starlark
load("@rust_xcross_toolkit//rust_xcross_toolkit/store:credentials.bzl", "play_credentials")

play_credentials(
    name = "play_credentials",
    service_account = ":service-account.json",
)

play_upload(
    name = "play_plan",
    artifact = ":app_aab",
    credentials = ":play_credentials",
    settings = {"package_name": "com.example.app"},
)
```

Menu names in the consoles change over time; the permission that matters is
"release builds" on the target app.

## App Store Connect API key

Consumed by `appstore_upload` / `store_upload(store = "appstore")` and
`notarize` - both use the same `appstore_credentials` target.

1. In [App Store Connect](https://appstoreconnect.apple.com):
   *Users and Access → Integrations (Keys) → App Store Connect API*.
2. *Generate API Key*, choose a name and a role (a role that can upload builds,
   e.g. *App Manager* or *Admin*; *Developer* is enough for notarization).
3. Download `AuthKey_<KEYID>.p8` **once**, and note the **Key ID** and the
   **Issuer ID** shown on the page.

```starlark
load("@rust_xcross_toolkit//rust_xcross_toolkit/store:credentials.bzl", "appstore_credentials")

appstore_credentials(
    name = "appstore_credentials",
    api_key = "@ci:AuthKey_ABC123.p8",
    issuer_id = "00000000-0000-0000-0000-000000000000",  # omit for individual keys
    key_id = "ABC123",
)

notarize(name = "pkg_notarized", package = ":app_pkg", credentials = ":appstore_credentials")
```

For a keychain-based setup, store the credentials once and reference the profile:

```sh
xcrun notarytool store-credentials AC_NOTARY --key AuthKey.p8 --key-id KEY --issuer ISSUER
```
```starlark
appstore_credentials(name = "appstore_credentials", keychain_profile = "AC_NOTARY")
```
The publisher stages the key at
`$HOME/.appstoreconnect/private_keys/AuthKey_<KEYID>.p8` for `altool`; you can
also place it there yourself.

## Microsoft Store (Entra ID)

Consumed by `microsoft_store_upload` / `store_upload(store = "windows")`.

1. In [Partner Center](https://partner.microsoft.com/dashboard) →
   *Account settings → User management → Microsoft Entra applications*,
   create (or associate) an Entra application and assign it a *Manager* role.
2. If you create it in the Azure portal: *App registrations → New
   registration*; then *Certificates & secrets → New client secret*; note the
   **tenant ID**, **client ID** and secret.
3. Find your app's **Store ID** in Partner Center under the app's product
   identity; this is the `application_id` setting.

```json
{ "tenant_id": "...", "client_id": "...", "client_secret": "..." }
```
```starlark
load("@rust_xcross_toolkit//rust_xcross_toolkit/store:credentials.bzl", "microsoft_store_credentials")

microsoft_store_credentials(
    name = "windows_credentials",
    azure = "//ci:azure.json",
)

microsoft_store_upload(
    name = "windows_plan",
    artifact = ":app_msix",
    credentials = ":windows_credentials",
    settings = {"application_id": "<Store ID>", "identity": "com.example.app"},
)
```

## Pairing with the secret store

Every credential above is a file label, so it can come straight from a
repository generated by the `secrets` module extension
(see [secret_store.md](secret_store.md)):

```starlark
load("@rust_xcross_toolkit//rust_xcross_toolkit/secret_store:defs.bzl", "secret_file")
load("@rust_xcross_toolkit//rust_xcross_toolkit/signing:config.bzl", "signing_config")
load("@rust_xcross_toolkit//rust_xcross_toolkit/store:credentials.bzl", "appstore_credentials")

secret_file(name = "apple_cert", repo = "@app_secrets", path = "apple/developer-id-installer.p12")

signing_config(
    name = "installer_signing",
    certificate = ":apple_cert",
    identity = "Developer ID Installer: Example (TEAM1234)",
    password_file = "@app_secrets//:apple/developer-id-installer.password",
)

appstore_credentials(
    name = "appstore_credentials",
    api_key = "@app_secrets//:apple/asc-key.p8",
    issuer_id = "00000000-0000-0000-0000-000000000000",
    key_id = "ABC123",
)
```

`password_file` (a label) differs from `password_path` (a string path): the
file becomes an action input, which is what a fetched secret is. Signing
actions are `no-cache`/`no-remote`, so the secret never reaches a cache.

## CI example (GitHub Actions)

```yaml
env:
  SIGNING_CERTIFICATE_PATH: ${{ runner.temp }}/cert.pfx
steps:
  - run: printf '%s' "$SIGNING_CERT_BASE64" | base64 --decode > "$SIGNING_CERTIFICATE_PATH"
    env:
      SIGNING_CERT_BASE64: ${{ secrets.SIGNING_CERT_BASE64 }}
  - run: bazel build //:installer --action_env=SIGNING_CERT_PASSWORD
    env:
      SIGNING_CERT_PASSWORD: ${{ secrets.SIGNING_CERT_PASSWORD }}
```

Repo rules read the client environment, so `SIGNING_CERTIFICATE_PATH` must be
exported (or passed with `--repo_env`).

## Test credentials committed in this repo

These are throwaway values, never use them for real distribution:

| File | Values |
| :-- | :-- |
| `examples/windows_app/signing/test.pfx` | subject `CN=Example`, empty password |
| `examples/android_app/signing/test.keystore` | alias `upload`, password `android` (set in `.bazelrc`) |
| `examples/macos_app/signing/test.p12` | subject `CN=Codesign Test`, password `test` (set in `.bazelrc` as `MACOS_SIGNING_PASSWORD`) |
| `tools/store_upload/testdata/test_key*.pem` | JWT test keys |

## Security notes

- Never commit real certificates, keystores or passwords.
- Pass passwords only through the environment, never argv or files.
- Keep signing/upload actions `no-cache`/`no-remote` (the rules do this).
- Protect your Play upload key: losing it requires a key reset with Google.
- Prefer short-lived Entra client secrets and rotate them.
