"""Store upload planning.

The `store_upload` rule produces a hermetic, diffable JSON plan for an
artifact. Publishing is a separate, non-hermetic step.
"""

load(
    "//rust_xcross_toolkit/store/private:upload.bzl",
    _appstore_upload = "appstore_upload",
    _microsoft_store_upload = "microsoft_store_upload",
    _play_upload = "play_upload",
    _store_upload = "store_upload",
)

appstore_upload = _appstore_upload
microsoft_store_upload = _microsoft_store_upload
play_upload = _play_upload
store_upload = _store_upload
