//! A minimal UniFFI library used by the examples.

uniffi::setup_scaffolding!();

#[uniffi::export]
pub fn add(left: u64, right: u64) -> u64 {
    left + right
}
