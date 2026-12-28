//! Shared options and language metadata for `test-correspondence`.

pub mod language_meta;
pub mod options;

pub use language_meta::{test_target_stem, FrontendLayout};
pub use options::{Check, Direction, Language, Options, RULE_ID};
