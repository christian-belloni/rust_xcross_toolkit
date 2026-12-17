# Store status

Read-only reports about an artifact's entry in a store. `store_status` inspects
a packaged artifact (and, when credentials are given, queries the store APIs)
and writes a JSON report. Every status target gets a runnable `<name>_summary`
companion that renders the JSON with the `store_upload` tool.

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
- Credentials are optional. Without them the report is derived from the
  artifact alone; with a `store_credentials` target the store APIs are queried.
- `play_status`, `appstore_status` and `microsoft_store_status` are shortcuts
  for a fixed store; the Microsoft one also takes `application_id`.
- The `_summary` target is tagged `manual`, so wildcard builds never build it.

The JSON report is a uniform schema across stores. See `store_upload.md` for
`store_credentials`, and the `status.bzl` docstrings for the exact attributes.
