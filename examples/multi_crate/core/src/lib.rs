//! Types shared by the multi-crate example.

uniffi::setup_scaffolding!();

use std::sync::atomic::{AtomicU64, Ordering};

/// A point in 2D space.
#[derive(uniffi::Record, Clone, Copy, Debug)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// A shape.
#[derive(uniffi::Enum, Debug)]
pub enum Shape {
    Circle { radius: f64 },
    Square { side: f64 },
}

/// Errors raised by the core crate.
#[derive(Debug, uniffi::Error)]
pub enum CoreError {
    Empty,
    BadValue { value: i64 },
}

impl std::fmt::Display for CoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CoreError::Empty => write!(f, "the shape is empty"),
            CoreError::BadValue { value } => write!(f, "bad value: {value}"),
        }
    }
}

impl std::error::Error for CoreError {}

/// A thread-safe counter object.
#[derive(uniffi::Object)]
pub struct Counter {
    value: AtomicU64,
}

#[uniffi::export]
impl Counter {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self {
            value: AtomicU64::new(0),
        }
    }

    /// Increments the counter and returns the new value.
    pub fn increment(&self) -> u64 {
        self.value.fetch_add(1, Ordering::SeqCst) + 1
    }
}

/// Adds two numbers.
#[uniffi::export]
pub fn core_add(a: u64, b: u64) -> u64 {
    a + b
}

/// Computes the area of a shape.
#[uniffi::export]
pub fn shape_area(shape: Shape) -> f64 {
    match shape {
        Shape::Circle { radius } => std::f64::consts::PI * radius * radius,
        Shape::Square { side } => side * side,
    }
}
