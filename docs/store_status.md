# Store status

Read-only reports about an application's entry in a store. `store_status` reads
a packaging target's providers (and, when credentials are given, queries the
store APIs) and writes a JSON report. The package itself is never built. Every
status target gets a runnable `<name>_summary` companion that renders the JSON
with the `store_upload` tool.

```starlark
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/store:status.bzl", "play_status")

play_status(
    name = "play_status",
    artifact = ":app_aab",
    credentials = ":play_credentials",
)
```

```sh
bazel run --config=android_arm64 //examples/android_app:play_status_summary
```

- The report target produces `<name>.status.json` and a `StoreStatusInfo`
  provider (`json`, `store`, `identity`).
- The store is inferred from `AppPackageInfo.metadata["artifact_kind"]`:
  `aab`/`apk` → `play`, `ipa`/`pkg`/`dmg` → `appstore`, `msix`/`msixbundle` →
  `windows`. Override it with `store`.
- Credentials are optional. Without them the report carries only the metadata
  derived from the packaging providers; with a `store_credentials` target the
  store APIs are queried.
- `play_status`, `appstore_status` and `microsoft_store_status` are shortcuts
  for a fixed store; the Microsoft one also takes `application_id`.
- The `_summary` target is tagged `manual`, so wildcard builds never build it.

## Querying without building the app

`store_status` never builds the package it inspects: only the packaging
target's providers are read at analysis time. The report therefore has
`"artifact": null` and no size or digest.

The identity comes from the packaging metadata, from an `AppMetadataInfo`
provider forwarded by the packaging rules, or from the `identity` attribute
(which overrides both):

- Apple packages forward the bundle id and the entitlements file.
- `android_package` (APK) forwards the merged manifest, which the tool reads for
  the final application id.
- `android_bundle` (AAB) forwards the `applicationId` from
  `android_application`'s `manifest_values` (read with an aspect, since
  rules_android exposes no provider for it).

Apple packages also forward the entitlements file used for signing, so the App
Store capability check compares the app's requested entitlements against the
store configuration without opening the IPA. The provisioning profile embedded
in the IPA is only used when the `store_upload` tool is given an artifact
directly. If the capability query itself fails (individual API keys cannot use
provisioning endpoints), the build still succeeds and `compatibility_error`
records the reason; the summary prints it.

`application_id` is required for Microsoft Store status.

Report fields: `store`, `identity`, `artifact` (always null), `latest_build`
(`id`, `train` for the App Store, `uploaded`), `latest_review`,
`latest_release`, `compatibility` and `compatibility_error`.

The JSON report is a uniform schema across stores. See `store_credentials.md`
for the credential targets and the `status.bzl` docstrings for the exact
attributes.
