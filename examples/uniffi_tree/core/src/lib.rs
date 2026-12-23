//! A UniFFI-enabled dependency crate.

uniffi::setup_scaffolding!();

#[uniffi::export]
pub fn core_add(left: u64, right: u64) -> u64 {
    left + right
}
