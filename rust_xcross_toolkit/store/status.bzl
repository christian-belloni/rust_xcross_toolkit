"""Read-only store status reports."""

load(
    "//rust_xcross_toolkit/store/private:status.bzl",
    _StoreStatusInfo = "StoreStatusInfo",
    _appstore_status = "appstore_status",
    _microsoft_store_status = "microsoft_store_status",
    _play_status = "play_status",
    _store_status = "store_status",
)

StoreStatusInfo = _StoreStatusInfo
appstore_status = _appstore_status
microsoft_store_status = _microsoft_store_status
play_status = _play_status
store_status = _store_status
