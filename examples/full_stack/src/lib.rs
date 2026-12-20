//! The shared core of the full_stack example: one Rust library, four
//! consumers (Swift, Kotlin, Android and Python).

uniffi::setup_scaffolding!();

#[uniffi::export]
pub fn add(left: u64, right: u64) -> u64 {
    left + right
}
