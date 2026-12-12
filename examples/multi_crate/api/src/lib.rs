//! The public crate of the multi-crate example.

uniffi::setup_scaffolding!();

use std::sync::Arc;

use multi_crate_core::{Counter, Point, Shape};

/// Distance between two points (external record type).
#[uniffi::export]
pub fn distance(a: Point, b: Point) -> f64 {
    ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt()
}

/// Scales a shape (external enum type).
#[uniffi::export]
pub fn scale_shape(shape: Shape, factor: f64) -> Shape {
    match shape {
        Shape::Circle { radius } => Shape::Circle {
            radius: radius * factor,
        },
        Shape::Square { side } => Shape::Square { side: side * factor },
    }
}

/// Returns an object defined in another crate.
#[uniffi::export]
pub fn new_counter() -> Arc<Counter> {
    Arc::new(Counter::new())
}

/// Async function; the foreign bindings provide the executor.
#[uniffi::export]
pub async fn async_double(value: u64) -> u64 {
    std::future::ready(value * 2).await
}

/// A trait foreign code can implement.
#[uniffi::export(foreign)]
pub trait Greeter: Send + Sync {
    fn greet(&self, name: String) -> String;
}

#[uniffi::export]
pub fn greet_with(greeter: Arc<dyn Greeter>, name: String) -> String {
    greeter.greet(name)
}

/// A (deprecated-style) callback interface.
#[uniffi::export(callback_interface)]
pub trait ValueCallback: Send + Sync {
    fn on_value(&self, value: u64);
}

#[uniffi::export]
pub fn report_value(callback: Box<dyn ValueCallback>, value: u64) {
    callback.on_value(value);
}

/// A custom type bridged over `u64`.
#[derive(Debug, Clone, Copy)]
pub struct Timestamp(pub u64);

uniffi::custom_newtype!(Timestamp, u64);

#[uniffi::export]
pub fn timestamp_after(base: Timestamp, delta: u64) -> Timestamp {
    Timestamp(base.0 + delta)
}

/// Options for [`repeat_label`]; `count` has a default value.
#[derive(uniffi::Record)]
pub struct RepeatOptions {
    pub label: String,
    #[uniffi(default = 2)]
    pub count: u32,
}

/// Function using a record with a defaulted field.
#[uniffi::export]
pub fn repeat_label(options: RepeatOptions) -> String {
    (0..options.count).map(|_| options.label.clone()).collect::<Vec<_>>().join(" ")
}

/// Error type raised by the API crate.
#[derive(Debug, uniffi::Error)]
pub enum ApiError {
    Negative { value: i64 },
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ApiError::Negative { value } => write!(f, "value must be non-negative, got {value}"),
        }
    }
}

impl std::error::Error for ApiError {}

#[uniffi::export]
pub fn checked_sqrt(value: i64) -> Result<f64, ApiError> {
    if value < 0 {
        Err(ApiError::Negative { value })
    } else {
        Ok((value as f64).sqrt())
    }
}
