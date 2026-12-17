# Store status

Read-only reports about an artifact's entry in a store. `store_status` inspects
a packaged artifact - or just its metadata - (and, when credentials are given,
queries the store APIs) and writes a JSON report. Every status target gets a
runnable `<name>_summary` companion that renders the JSON with the
`store_upload` tool.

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
  `windows`. Override it with `store`; it is required when there is no artifact.
- Credentials are optional. Without them the report is derived from the
  artifact alone; with a `store_credentials` target the store APIs are queried.
- `play_status`, `appstore_status` and `microsoft_store_status` are shortcuts
  for a fixed store; the Microsoft one also takes `application_id`.
- The `_summary` target is tagged `manual`, so wildcard builds never build it.

## Querying without building the app

The artifact is optional. Everything the store APIs need is metadata, so you
can pass `identity` (the package name, bundle id or MSIX identity) instead of a
package and skip the application build entirely:

```starlark
play_status(
    name = "play_status_metadata",
    identity = "com.example.app",
    credentials = ":play_credentials",
)
```

With `artifact` set, `artifact_details = False` keeps the analysis-time metadata
(kind and identity inference) but does not pass the file to the action, so the
app is not built either. The report then has `"artifact": null`, and the size,
digest and App Store capability check are unavailable - the capability check
reads the profile embedded in the IPA, so it needs the real artifact.
`application_id` is required for Microsoft Store status.

The JSON report is a uniform schema across stores. See `store_credentials.md`
for the credential targets and the `status.bzl` docstrings for the exact
attributes.
