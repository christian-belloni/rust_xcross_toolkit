# Secret store

A zero-knowledge secrets service for build credentials (certificates,
passwords, API keys), partitioned by teams and users, with a Bazel
integration that fetches secrets at build time.

Status: implemented - crypto core, server and dashboards, client flows, Bazel integration, and Apple/Android signing conventions.

## Binaries

| Binary | Package | Role |
| :-- | :-- | :-- |
| `secret_store` | `//tools/secret_store` | Server: HTTP API, dashboards, storage |
| `secretctl` | `//tools/secretctl` | Client: identity, encryption, team management, Bazel fetch |

The server never receives plaintext secrets or private keys. All encryption
and decryption happens in `secretctl` on a local machine, before upload.

`@secretctl_toolchain//:secretctl` is runnable with `bazel run` from the prebuilt
toolchain, so no global install is needed:

```sh
bazel run @secretctl_toolchain//:secretctl -- keygen
bazel run @secretctl_toolchain//:secretctl -- login --server https://secrets.example.com --email admin@example.com
```

Every `secretctl ...` command in this document works the same way:
`bazel run @secretctl_toolchain//:secretctl -- <command>`.

### Client session

`secretctl login` keeps the session in `~/.config/secretctl/credentials.json`.
The file holds only the server and email; the bearer token goes to the
platform keychain (macOS Keychain, Windows Credential Manager, Linux Secret
Service). An explicit `--credentials <file>` keeps the token in that 0600 file
(for CI and the Bazel repository rule), and
`SECRETCTL_CREDENTIAL_STORE=auto|file|keychain` overrides the choice. A legacy
file containing a token is migrated to the keychain on first use.

## Cryptography

### Primitives

- **Hybrid PQ KEM**: ML-KEM-768 (FIPS 203) combined with X25519. Both shared
  secrets are concatenated and run through HKDF-SHA256 to derive a 32-byte
  key. The hybrid hedges ML-KEM against implementation risk and X25519 against
  future quantum attacks.
- **AEAD**: AES-256-GCM (hardware accelerated on Apple silicon and x86-64).
  Nonces are 96-bit random values; a key is never used twice for the same
  nonce.
- **Password protection**: Argon2id with a per-file salt, then AES-256-GCM.

### Key hierarchy

```
identity keypair (per user, private key never leaves the machine)
  └─ wraps ─┐
team key (32 random bytes, one per team)  ◄─┘
  └─ encrypts → team secrets (store credentials, certificates, ...)
user key (per user, wrapped by the identity)
  └─ encrypts → user secrets (debug certificates, ...)
```

- A **team key** is wrapped once per member (a `wrapped_keys` row), so a member
  can unwrap it with their identity private key.
- A **user key** is wrapped by the owner's identity only.
- Removing a member rotates the team key and re-wraps it for the remaining
  members; secrets are re-encrypted on their next write (or eagerly by the
  rotation command).
- **Recovery**: there is none for the identity private key. A team admin can
  re-wrap the team key for a member who generated a new identity. Losing the
  identity also loses the user's own secrets.

### Envelope format

Versioned, self-describing, stored as an opaque blob:

```
magic "SSK1" | version | x25519 ephemeral public (32) | ml-kem ciphertext (1088)
| nonce (12) | AES-256-GCM ciphertext
```

The server treats it as bytes; only `secretctl` parses it. `secretctl`
rejects an unknown version byte instead of guessing.

### Hybrid KEM combiner

The identity keypair is two independent key agreements, X25519 (RFC 7748) and
ML-KEM-768 (FIPS 203). Wrapping a 32-byte key for a recipient runs:

```
ss_ecdh = X25519(ephemeral_secret, recipient_x25519_public)        (32 bytes)
(ct_kem, ss_kem) = ML-KEM-768.Encapsulate(recipient_mlkem_public)  (32 + 1088 bytes)
key     = HKDF-SHA256(ikm  = ss_ecdh || ss_kem,
                      salt = <empty>,
                      info = "secretctl hybrid kem v1",
                      L    = 32)
```

`key` then encrypts the wrapped key with AES-256-GCM under a fresh random
96-bit nonce. The envelope carries `ct_kem` (the ML-KEM ciphertext) and the
X25519 ephemeral public key; the shared secrets never leave the machine.
Unwrapping recomputes `ss_ecdh = X25519(identity_x25519, ephemeral_public)` and
`ss_kem = ML-KEM-768.Decapsulate(identity_mlkem, ct_kem)`, then repeats the same
HKDF. An empty HKDF salt means `HashLen` zero bytes, per RFC 5869.

Why this shape:

- **Either component alone should hide the key.** HKDF-Extract is used as a
  dual PRF: if either `ss_ecdh` or `ss_kem` is uniformly random and unknown to
  the attacker, the derived key is hoped to be indistinguishable from random
  even when the other one is known. Under that standard heuristic, breaking
  the wrap requires breaking both X25519 and ML-KEM, not just one (the
  heuristic is assumed, not proven for this construction).
- **No attacker-controlled branching.** The same code path runs for every
  recipient; there is no check on which component is "stronger".
- **The AEAD authenticates the result.** A substituted ciphertext, nonce or
  ephemeral key changes the derived key or fails the GCM tag.

Relationship to standardized combiners: X-Wing (the CFRG draft for
X25519 + ML-KEM-768) hashes `ss_mlkem || ss_x25519 || ct_mlkem || pk_x25519`
with SHA3-256, binding both ciphertexts and the recipient public key into the
input. The secretctl construction does not include that context; it relies on
the shared secrets alone. That is the widely used "concatenate then KDF"
pattern (TLS 1.3 hybrid groups use a comparable KDF combiner), but unlike
X-Wing it has no accompanying security proof, and there is no binding between
the KEM ciphertext and the derived key beyond the shared secret itself. The
construction predates X-Wing's finalization; switching to a standardized
combiner is a future format change.

The `"secretctl hybrid kem v1"` label and the version byte are part of the
format. Any change to the combiner must bump `VERSION` and the label, and
`unwrap` keeps accepting older versions only if a new decoder is added
deliberately.

### Per-secret encryption keys

Team secrets are not encrypted directly under the team key. Each secret gets:

```
secret_key = HKDF-SHA256(ikm  = team_key,
                         salt = "secretctl secret key v1",
                         info = secret name (e.g. "apple/profiles/TEAM/com.example.app/app-store.mobileprovision"),
                         L    = 32)
```

This keeps a random 96-bit GCM nonce safe across a whole team: nonce reuse would
otherwise become more likely as the number of secrets grows. The name is bound
into the key, so a ciphertext moved to another secret name fails to decrypt.
Older secrets encrypted with the team key still decrypt (the client falls back)
and are rewritten under the derived key on the next write or rotation.

## Out-of-band public-key exchange

The server never distributes trust material. The flow is:

1. **Key generation.** The user runs `secretctl keygen`. It creates an
   identity keypair (ML-KEM-768 + X25519) and stores the private key encrypted
   with the user's passphrase (`~/.config/secretctl/identity.key`, mode 0600).
   `secretctl pubkey` prints the public bundle and its SHA-256 fingerprint.
2. **Out-of-band exchange.** The public bundle is sent to the team admin over
   an independent channel (chat, email, signed message). Both parties compare
   the fingerprint out of band before trusting it.
3. **Grant.** The admin runs
   `secretctl team add-member --team <team> --email <member> --pubkey <file>`.
   The admin's client unwraps the team key and wraps it to the member's public
   keys, then uploads the wrapped key.
4. **Accept.** The member fetches the wrapped team key and secrets with
   `secretctl get`.
5. **Revoke.** `secretctl team remove-member` rotates the team key, re-wraps
   it for the remaining members and marks the old secrets for re-encryption.

The server stores public keys and wrapped keys as opaque data. Member keys are
compared by fingerprint before wrapping, and the team key itself has a
fingerprint (`secretctl team create/grant/rotate` print it and
`secretctl team fingerprint --team <name>` recomputes it; it is hex SHA-256
with a domain prefix) that can be shared out of band. Setting
`--team-key-fingerprint` (or `SECRETCTL_TEAM_KEY_FINGERPRINT`) makes the client
reject an unwrapped team key with a different fingerprint, which detects a
server substituting another wrapped key. The check is opt-in because the
fingerprint has to come from a trusted channel first.

## Data model

| Table | Columns |
| :-- | :-- |
| `users` | id, email, password_hash, role (`user`/`super_admin`), created_at |
| `identities` | user_id, public_key, fingerprint |
| `teams` | id, name, created_at |
| `team_members` | team_id, user_id, role (`admin`/`member`) |
| `applications` | team_id, platform (`play`/`apple`/`microsoft`/generic), app_id |
| `secrets` | id, owner (`team:<id>`/`user:<id>`), store (`play`/`apple`/`microsoft`/`generic`), kind, name, version, content_type, ciphertext |
| `wrapped_keys` | owner, user_id, key_type (`team`/`user`), ciphertext |
| `api_tokens` | user_id, token_hash, created_at, last_used_at |
| `login_attempts` | key (email + address), count, started_at |
| `audit_log` | actor, action, object, timestamp |

Metadata (names, owners, timestamps) is not encrypted. Secret values are.

## Server API (v1)

```
POST /api/v1/auth/login              -> bearer token (dashboards use a session cookie)
GET  /api/v1/me
GET  /api/v1/teams                  POST /api/v1/teams
GET  /api/v1/teams/{t}/members      POST /api/v1/teams/{t}/members
DELETE /api/v1/teams/{t}/members/{u}
GET  /api/v1/teams/{t}/apps         POST /api/v1/teams/{t}/apps
GET  /api/v1/teams/{t}/secrets      PUT  /api/v1/teams/{t}/secrets/{name}
GET  /api/v1/teams/{t}/secrets/{name}
GET  /api/v1/teams/{t}/keys         PUT  /api/v1/teams/{t}/keys/{user}
GET  /api/v1/user/secrets           PUT  /api/v1/user/secrets/{name}
GET  /api/v1/keys                  PUT  /api/v1/keys
```

Dashboards: `/login`, `/` (user), `/teams/{t}` (team admin), `/admin`
(super admin). Server-rendered HTML, embedded in the binary.

## Bazel integration

`//rust_xcross_toolkit/secret_store:extensions.bzl` fetches and decrypts
secrets during the fetch phase:

```starlark
secrets = use_extension("@rust_xcross_toolkit//rust_xcross_toolkit/secret_store:extensions.bzl", "secrets")
secrets.team(name = "app_secrets", team = "my_team", all = True, prefix = "apple/")
use_repo(secrets, "app_secrets")
```

- `all = True` exports every team secret (optionally filtered by `prefix`);
  otherwise list files with the `secret` tags or a `secrets = {"file": "name"}`
  dict on the team tag.
- Secret names may be hierarchical (`apple/profiles/<team>/<bundle>/...`) and
  become directories in the generated repository (files are mode 0600 with a
  `secrets` filegroup).
- `visibility` on the `team` tag (default `["//visibility:public"]`) sets the
  visibility of the generated package and its exported files, so a team can
  restrict who may reference its secrets.
- Bazel caches fetched repositories. After rotating secrets, change the
  `refresh` value on the `team` tag (or run `bazel sync --only=<repo>`) to
  refetch them.
- `signing_config`, `appstore_credentials` and rules_apple accept the files
  directly; see [credentials.md](credentials.md) for the pairing.
- The identity key, credentials and passphrase come from attributes or from
  `SECRETCTL_KEY_PATH`, `SECRETCTL_CREDENTIALS`, `SECRETCTL_PASSWORD` (or
  `SECRETCTL_PASSWORD_PATH`), the same convention as the signing certificate.
  `SECRETCTL_CA_CERT` optionally pins the server's TLS certificate (a PEM
  file replaces the default roots), `ASC_CA_CERT` pins App Store Connect, and
  `SECRETCTL_TEAM_KEY_FINGERPRINT` makes the client reject a team key whose
  fingerprint does not match. By default the client trusts the compiled-in
  Mozilla WebPKI roots; `SECRETCTL_TLS_ROOTS=platform` (alias `system`) uses
  the operating system trust store instead (macOS Keychain, Windows
  certificate store, Linux system certificates), and `ASC_TLS_ROOTS=platform`
  does the same for App Store Connect. A pinned `*_CA_CERT` takes precedence.
- The client is the prebuilt `@secretctl_toolchain//:secretctl` by default;
  `client_path` (or `SECRETCTL_PATH`) overrides it for local builds.

## Apple signing conventions

`//rust_xcross_toolkit/secret_store:apple.bzl` infers signing material from
conventional names, so a consuming rule only passes the bundle id and team id:

```
apple/developer-id-application.p12     apple/developer-id-application.password
apple/developer-id-installer.p12       apple/developer-id-installer.password
apple/asc-key.p8
apple/profiles/<team-id>/<bundle-id>/app-store.mobileprovision
apple/profiles/<team-id>/<bundle-id>/development.mobileprovision
apple/profiles/<team-id>/<bundle-id>/ad-hoc.mobileprovision
apple/profiles/<team-id>/<bundle-id>/mac-app-store.provisionprofile
apple/profiles/<team-id>/<bundle-id>/mac-development.provisionprofile
apple/profiles/<team-id>/<bundle-id>/mac-direct.provisionprofile
apple/profiles/<team-id>/<bundle-id>/<kind>.metadata.json
```

iOS profiles use the `.mobileprovision` extension and macOS profiles use
`.provisionprofile`; the kind names carry the platform (`app-store`,
`development`, `ad-hoc` for iOS; `mac-app-store`, `mac-development`,
`mac-direct` for macOS). The profile kind is inferred from the plist payload:
`get-task-allow` and `ProvisionedDevices` for iOS, and `Platform` plus
`ProvisionsAllDevices` for macOS (`mac-direct`).

`secretctl apple import --input <file>` validates a profile, infers that name
from its contents and stores the profile with its metadata JSON.
`secretctl apple profile` does the same after downloading or creating the
profile through the App Store Connect API, and `secretctl apple issue` creates
a certificate (RSA 2048 CSR), pairs it with its key into a p12 and stores the
p12 and its random password. For development, ad-hoc and `mac-development`
profiles, `secretctl apple profile --all-devices` uses every device already
registered for the platform in App Store Connect; otherwise pass
`--devices <file>` with one UDID per line. Profile metadata (expiry, bundle, team,
certificate fingerprints) is also visible in the team dashboard, which lists
every stored secret with its kind and content type.

```starlark
apple_signing(name = "signing", bundle_id = "com.example.app", team_id = "TEAM1234",
              asc_key_id = "ABC123", asc_issuer_id = "...",
              secrets = "@app_secrets")
apple_signing_config(name = "installer", signing = ":signing", role = "installer")
apple_profile(name = "appstore_profile", signing = ":signing", kind = "app-store")
ios_application(..., provisioning_profile = ":appstore_profile")
apple_profile(name = "mac_app_store_profile", signing = ":signing", kind = "mac-app-store")
macos_application(..., provisioning_profile = ":mac_app_store_profile")
```

`apple_signing` returns `AppleSigningInfo` plus one provider per available
profile (`AppStoreProfileInfo`, `DevelopmentProfileInfo`, `AdHocProfileInfo`,
`MacAppStoreProfileInfo`, `MacDevelopmentProfileInfo`, `MacDirectProfileInfo`),
so consumers require the provider they need and never mention the application.
The key id and issuer id are not secrets, so they are attributes; the issuer is
optional (individual App Store Connect keys have none).
`appstore_credentials_from_signing` turns the same material into store
credentials, and `apple_profile` validates the profile (expiry, bundle id,
team id, kind) with `profile_check`, outputting a checked copy with the
platform's extension. Its `metadata` output
group holds the expiry/bundle/team/certificate JSON, `min_days` fails the build
when the profile expires too soon, and `match_certificates` requires the
profile to contain the application signing certificate. `apple_profile_setup`
is an executable rule (`bazel run`) that checks the profile in the secret
store and prompts to create, download or import it when it is missing or
invalid.

## Android signing conventions

`//rust_xcross_toolkit/secret_store:android.bzl` uses one team-scoped tree
(one keystore can sign many applications):

```
android/keystore.jks   android/keystore.password
android/keys/<alias>.password   android/key.password (fallback)
android/play-service-account.json
android/upload-certificate.pem
```

When `android/upload-certificate.pem` (or `.der`/`.cer`) is present,
`android_signing_config_from_secrets` checks that the keystore alias holds
exactly that certificate - the one Google Play registered for uploads - before
`apksigner` runs. Scope the Play service account to the Play Developer API and
the applications it manages: the JSON is stored as a team secret, so its
permissions are the operator's responsibility.

```starlark
android_signing(name = "android", key_alias = "upload", secrets = "@app_secrets")
android_signing_config_from_secrets(name = "android_signing", signing = ":android")
play_credentials_from_signing(name = "play", signing = ":android")
```

`android_signing` returns `AndroidSigningInfo`; the adapters turn it into
`SigningInfo` (for `sign_android`) and Play `StoreCredentialsInfo`. The key
alias is the one non-file input, so it is required.

## Deployment

- One static binary plus a JSON config file (`listen`, `database`,
  `storage`, `base_url`, `trust_forwarded_for`). `secret_store verify-audit
  --config config.json` checks the audit hash chain. Set `trust_forwarded_for`
  only behind a proxy that overwrites `X-Forwarded-For`: it switches login
  rate limiting from the peer address to the forwarded client address.
- TLS is terminated by a proxy or ingress; the server speaks plain HTTP.
- Docker image, a raw Kubernetes example
  (`tools/secret_store/kubernetes.yaml`) and a Helm chart
  (`tools/secret_store/helm/secret-store`):
  `helm install secret-store tools/secret_store/helm/secret-store -n secrets --create-namespace`.
- Pluggable backends behind the `Database` and `BlobStore` traits:
  - `database`: a path selects redb (pure Rust, embedded); a
    `postgres://`/`postgresql://` URL selects PostgreSQL.
  - `storage`: a path selects the filesystem; an `s3://bucket/prefix` URL
    selects S3. Credentials resolve like the AWS SDKs: `AWS_ACCESS_KEY_ID` /
    `AWS_SECRET_ACCESS_KEY` (with optional `AWS_SESSION_TOKEN`), a web identity
    role (`AWS_WEB_IDENTITY_TOKEN_FILE` + `AWS_ROLE_ARN`, e.g. IRSA), a
    container endpoint (`AWS_CONTAINER_CREDENTIALS_*`) or instance metadata
    (IMDSv2). `AWS_REGION` and `AWS_ENDPOINT_URL` configure the endpoint.
  - Bundled SQLite is not usable here: its C build script fails rules_rs's
    hermeticity check.

### S3 storage

Blob storage can live in S3 (or any S3-compatible service) while the metadata
stays in redb or Postgres:

```json
{
  "listen": "0.0.0.0:8080",
  "database": "postgres://secret_store@db.example.com/secrets",
  "storage": "s3://my-secret-store/blobs",
  "base_url": "https://secrets.example.com"
}
```

The S3 backend stores only ciphertext blobs (values are encrypted by
`secretctl` before upload), so the bucket never sees plaintext secrets. Grant
the role access to that prefix and enable default encryption and versioning.

Credentials resolve like the AWS SDKs, in order:

| Source | Variables |
| :-- | :-- |
| Static keys | `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`, optional `AWS_SESSION_TOKEN` |
| Web identity (IRSA, OIDC) | `AWS_WEB_IDENTITY_TOKEN_FILE`, `AWS_ROLE_ARN`, optional `AWS_ROLE_SESSION_NAME` |
| Container credentials | `AWS_CONTAINER_CREDENTIALS_RELATIVE_URI` or `_FULL_URI`, optional `AWS_CONTAINER_AUTHORIZATION_TOKEN_FILE` |
| Instance metadata | IMDSv2 (no variables) |

`AWS_REGION` (or `AWS_DEFAULT_REGION`) sets the region and
`AWS_ENDPOINT_URL` points at MinIO, LocalStack or another compatible service.
`AWS_EC2_METADATA_DISABLED=true` skips the metadata attempt.

- **Docker**: pass the variables with `-e` or `--env-file`; on ECS/EC2 the
  container/instance endpoints work without keys.
- **Kubernetes**: use an IRSA-annotated service account
  (`eks.amazonaws.com/role-arn`) so the pod gets the web identity variables,
  or reference a credentials Secret with `env`/`envFrom`.
- **Helm**: `config.storage: s3://my-secret-store/blobs` renders the URL into
  the ConfigMap; add credentials with `extraEnv`/`extraEnvFrom` or use
  `serviceAccount.annotations` for IRSA. If the config also carries a Postgres
  password, put the whole `config.json` in a Secret and set
  `existingConfigSecret` instead of using the ConfigMap.
- With both database and blobs remote, `persistence.enabled: false` is enough;
  with redb, keep the volume for the database.

## Threat model

- **Server compromise**: the attacker gets ciphertext, wrapped keys, public
  keys and metadata. Decryption needs a member's identity private key.
- **Malicious server**: can deny service, serve stale ciphertext (rollback) or
  wrong metadata. Clients pin versions in the audit log to detect rollback.
- **Team admin**: holds the team key and can read team secrets by design.
- **Lost device**: only a team admin re-wrap recovers team access.
- **Post-quantum**: stored ciphertext must stay confidential against future
  quantum attackers (harvest now, decrypt later), hence the hybrid KEM.

## Development process

After each phase is complete, run a security audit of the new code and report
critical issues before starting the next phase. Findings are recorded in the
audit log below with a severity (`critical`, `high`, `medium`, `low`) and
either a fix or the reason it is deferred.

## Security audit log

### Phase 7 - Apple signing material generation

| Severity | Finding | Status |
| :-- | :-- | :-- |
| high | `apple issue` holds the RSA private key, the p12 and its password in ordinary process memory (no zeroization), like every other key in the client. | fixed: the key PEM, p12 and password are `Zeroizing` (the rsa crate zeroizes its private key on drop; rcgen/ring internals are outside our control). |
| medium | `apple issue` and `apple profile` store several secrets in sequence; a failure between PUTs leaves a profile without its metadata (or a p12 without its password). Re-running the command repairs it. | accepted, re-run is idempotent. |
| medium | `match_certificates` passes the p12 password file as an action input. The action is `no-cache`/`no-remote`, but local action caches could still see it. | accepted, documented (same as `password_file`). |
| medium | The App Store Connect certificate/profile creation trusts the server's TLS chain; there is no certificate pinning. | fixed: `ASC_CA_CERT` pins the App Store Connect client (the secret server uses `SECRETCTL_CA_CERT`). |
| low | Profile metadata is stored as an encrypted secret, so the dashboard lists it with its kind and content type but cannot display the expiry (zero knowledge). | documented |
| low | The `apple_profile_setup` script downloads the profile into a `mktemp -d` directory (mode 0700) and removes it on exit; the profile is not secret material but carries device UDIDs. | accepted |
| - | `profile_check` matches the profile's embedded certificates against the signing p12 (opt-in `match_certificates`), emits expiry/bundle/team JSON (`metadata` output group), and supports a minimum remaining validity (`min_days`). | fixed |

### Phase 6 - S3 and Postgres backends

| Severity | Finding | Status |
| :-- | :-- | :-- |
| high | S3 credentials come from the process environment, so the server holds long-lived cloud credentials; instance roles would be better. | fixed: the credential chain supports web identity (IRSA), container endpoints and instance metadata (IMDSv2) before falling back to environment keys. |
| medium | One Postgres connection behind a mutex serializes every query, and the sync client parks a tokio worker per call (`block_in_place`). | accepted for 1.0: a blocking pool (default 8, `SECRET_STORE_POSTGRES_POOL`) removes the serialization; an async client is a post-1.0 improvement. |
| medium | The SigV4 signing for S3 is hand-written; tests assert the request shape, not a signature validated against AWS. | fixed: a unit test reproduces AWS's documented GET Object signature exactly. |
| medium | `touch_token` is still a no-op on both backends. | fixed: token use is recorded (at most once an hour) and expiry slides with it on redb and Postgres. |
| - | Backend selection is by URL scheme; both blob stores validate keys; the Postgres backend is tested against a real server (users, tokens, teams, members, wrapped keys, versioned secrets, audit) and through the server API. | fixed |

### Android convention

| Severity | Finding | Status |
| :-- | :-- | :-- |
| high | The keystore check validates the password and alias but not that the keystore holds Google's registered upload certificate. | fixed: an `android/upload-certificate.pem` in the secret tree (or `--expected-certificate`) is compared with the alias certificate before signing. |
| medium | The Play service account JSON carries broad Play Console permissions; the store only records it as a team secret. | documented: scope the service account to the Play Developer API; the secret store cannot narrow its permissions. |
| medium | The checked keystore and profile copies were cacheable action outputs (copies of credentials). | fixed: both actions are `no-cache`/`no-remote`. |
| medium | Suffix matching cannot tell two secret repositories apart (same as Apple). | documented |
| low | The key alias appears in argv (not a secret). | accepted |
| - | A wrong password or alias fails before `apksigner`, and the keystore is only copied when valid. | fixed |

### Phases A-D - fetch-all, pairing and conventions

| Severity | Finding | Status |
| :-- | :-- | :-- |
| high | `all = True` hands the build every team secret (least privilege is lost). | accepted, opt-in; `prefix` narrows it |
| high | `apple_signing` trusts whatever files are in the repository: nothing checks that the certificate matches the profile. | accepted: `profile_check` can match the profile's certificates against the signing p12 (`match_certificates`); it stays opt-in because fixtures may not carry a real p12. |
| medium | Suffix matching cannot tell two secret repositories apart; passing more than one silently picks the first. | documented: pass one repository. |
| medium | `apple_signing` returns providers with empty fields when files are missing; only the adapters fail. | accepted: the `require` attribute fails at analysis time for missing material; consumers still check the fields they use. |
| medium | `password_file` becomes an action input (unlike `password_path`); signing actions are no-cache/no-remote but local action caches could still see it. | accepted, documented |
| medium | The profile plist is located by its XML markers, so a crafted profile could hide an earlier payload. | accepted (secret input), noted |
| low | `asc_key_id`/`asc_issuer_id` are plain strings on the target (not secrets). | accepted |
| - | Hierarchical names are validated per segment on the server, the client and the repository rule; reserved names are rejected; fetched files are 0600. | fixed |

### Phase 5 - Bazel integration

| Severity | Finding | Status |
| :-- | :-- | :-- |
| high | Decrypted secrets are written into the output base's external repository; file permissions are now 0600, but anything that can read the output base could read them. | accepted: inherent to fetching secrets into a Bazel repository; files are 0600. |
| high | The repository rule trusts the credentials from the environment and the server's TLS chain; there is no certificate pinning. | fixed: `SECRETCTL_CA_CERT` pins the secret server and `ASC_CA_CERT` pins App Store Connect. |
| medium | The generated package is public: every target in the workspace can read the fetched secrets. | accepted: `visibility` on the `secrets.team(...)` tag can restrict the generated package (the default stays public for compatibility). |
| medium | Rotated secrets are not refetched automatically (Bazel caches repositories); `bazel sync --only=<repo>` is needed. | accepted: bump the `refresh` value on the `team` tag, or run `bazel sync --only=<repo>`. |
| medium | `client_path` (and `SECRETCTL_PATH`) bypass the hermetic client label. | accepted: an explicit operator override, documented; the operator already controls the build. |
| - | Secret file names are validated to stay inside the generated repository. | fixed |

### Phase 4 - client flows

| Severity | Finding | Status |
| :-- | :-- | :-- |
| high | `secretctl team grant` trusts the public key the server returns for a member: a malicious server could substitute its own key and receive the team key. | fixed: `--fingerprint` must match the member key, otherwise the CLI prompts with the fingerprint before wrapping. |
| high | Team-key rotation was not crash-safe: a failure after re-encrypting secrets could lose the new key and leave the team unable to decrypt. | fixed: the new key is staged as `team_next` for every member, secrets are re-encrypted, then the staged keys are promoted. |
| medium | The credentials file stores the bearer token in plaintext (0600); a platform keychain would be better. | fixed: the token is kept in the platform keychain by default (an explicit `--credentials` file keeps the old behavior for CI); the descriptor file only holds server and email. |
| medium | Team and user keys are held in plain `Vec<u8>` in memory and not zeroized. | accepted: derived keys, team keys, random keys and decrypted plaintext are `Zeroizing`; the identity key types zeroize on drop. |
| - | Team and secret names are validated before being used in URL paths; `keygen` honours `--output` and creates its parent directory. | fixed |

### Phase 3 - administration and audit

| Severity | Finding | Status |
| :-- | :-- | :-- |
| high | The login rate limiter is per process, keyed by email: it resets on restart, is not shared across replicas, and lets anyone lock a user out for the window. | fixed: counters live in the database (shared across replicas and restarts), keyed by email and client address (and per address), so another address cannot lock a user out. `trust_forwarded_for` picks the client address behind a proxy. |
| medium | Dashboard forms rely on the `SameSite=Strict` session cookie only, with no CSRF token. | fixed: every dashboard form (including sign-in) carries a double-submit CSRF token checked against an HttpOnly cookie. |
| medium | Removing a member cannot rotate the team key server-side (zero knowledge); the dashboard only records the removal in the audit log and the admin must run `secretctl team rotate`. | accepted: `secretctl team remove --team ... --email ...` rotates the key before deleting the member; the dashboard records the removal and asks for a rotation. |
| medium | The audit log is append-only by convention but not tamper-evident (no hash chain). | fixed: entries are hash-chained (with an advisory lock across replicas), `verify_audit` checks the chain and `secret_store verify-audit --config ...` runs it. |
| low | The last super admin can demote themselves, locking administration out. | fixed: both the API and the dashboard reject demoting the last super admin. |
| - | Tokens expire after 30 days without use and logout revokes them; login is rate limited; the session cookie is `Secure` when `base_url` is https. | fixed |

### Phase 2 - server MVP

| Severity | Finding | Status |
| :-- | :-- | :-- |
| high | API tokens never expire and there is no token management endpoint; a leaked token is valid forever. | accepted for 1.0: tokens expire 30 days after their last use and logout revokes them; a per-token management endpoint is post-1.0. |
| high | No rate limiting on login, so passwords can be brute-forced. | fixed: failed attempts are limited per email and address, and per address. |
| medium | The session cookie lacks `Secure`; it should be set when `base_url` is https. | fixed: the cookie is `Secure` when `base_url` is https. |
| medium | Removing a member leaves the team key unrotated, so the removed member can still decrypt old secrets and any wrapped keys they kept. | accepted: `secretctl team remove` rotates and re-encrypts; a removed member can still read what they fetched before removal, which rotation cannot undo. |
| medium | No audit log yet, so actions are not traceable. | fixed: the server records an audit log. |
| low | Database and blob files use default permissions (they hold only ciphertext and hashes). | fixed: the redb file is 0600 and the blob root/tree/files are 0700/0600 on unix. |
| - | Request bodies are capped at 16 MiB; logout revokes the session token; storage keys are guarded against traversal; tokens are stored hashed and passwords use Argon2id; templates auto-escape. | fixed |

### Phase 1 - crypto core

| Severity | Finding | Status |
| :-- | :-- | :-- |
| critical | The identity private key was written with default file permissions (0644), readable by other users. | fixed: the file is created with mode 0600. |
| critical | Argon2 parameters were implicit crate defaults and were not recorded, so a parameter change would make existing identity files undecryptable. | fixed: Argon2id (64 MiB, t=3, p=1) is explicit and stored in the file header. |
| high | The decrypted identity bytes were not zeroized. | fixed: the plaintext is held in `Zeroizing`. |
| high | Wrapped keys are anonymous: a malicious server can substitute an envelope and the receiver cannot tell. | accepted: team key fingerprints are printed and can be enforced with `--team-key-fingerprint`/`SECRETCTL_TEAM_KEY_FINGERPRINT`; enforcement is opt-in because the fingerprint must be exchanged first. |
| medium | 96-bit random nonces with a long-lived team key: collision risk grows with the number of secrets. | fixed: each secret is encrypted under an HKDF-derived per-secret key (old secrets still decrypt and are migrated on the next write). |
| medium | The hybrid KEM combiner is a custom HKDF construction rather than a standardized combiner (e.g. X-Wing). | documented: see [Hybrid KEM combiner](#hybrid-kem-combiner); it uses only standard primitives but has no formal proof or context binding. |

## Phases

1. Crypto core in `secretctl` (identity, wrap/unwrap, encrypt/decrypt) with
   test vectors.
2. Server MVP: config, SQLite + filesystem, auth, teams/users/secrets API,
   user dashboard, Dockerfile.
3. Team and super admin dashboards, invites, rotation, per-store sections,
   audit log.
4. Client flows: login, team management, secret get/put, key rotation.
5. Bazel extension and repository rule (see `docs/toolchains.md` for the
   existing toolchain pattern).
6. Postgres/S3 backends, Kubernetes example, end-to-end tests.
