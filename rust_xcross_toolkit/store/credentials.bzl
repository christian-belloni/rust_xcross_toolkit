"""Store credential declarations.

`store_credentials` is the low-level rule; the per-store macros set the store
and the canonical credential roles for you.
"""

load(
    "//rust_xcross_toolkit/store/private:credentials.bzl",
    _appstore_credentials = "appstore_credentials",
    _microsoft_store_credentials = "microsoft_store_credentials",
    _play_credentials = "play_credentials",
    _store_credentials = "store_credentials",
)

appstore_credentials = _appstore_credentials
microsoft_store_credentials = _microsoft_store_credentials
play_credentials = _play_credentials
store_credentials = _store_credentials
