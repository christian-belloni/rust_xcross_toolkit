//! The top-level UniFFI crate: its uniffi.toml applies to the whole tree.

uniffi::setup_scaffolding!();

#[uniffi::export]
pub fn app_add(left: u64, right: u64) -> u64 {
    tree_core::core_add(left, right)
}
