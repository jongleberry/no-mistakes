//! The published library links the core engine with all rule implementations.

pub use no_mistakes_core::*;
pub use registration::dynamodb::api as dynamodb_api;

mod registration;
