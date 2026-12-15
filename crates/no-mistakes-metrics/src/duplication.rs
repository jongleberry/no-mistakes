//! Token-based duplication detection for prepared JavaScript, TypeScript, Rust, and tree-sitter sources.

mod detect;
mod rust;
mod tokens;

pub use cpd_core::detect::MIN_GAP_SIMILARITY;
pub use detect::{detect, detect_selected, CloneMatch, CloneSpan, DuplicationSource};
pub use rust::collect_rust_tokens;
pub use tokens::{collect_tokens, DuplicationTokenKind, SourceToken, TokenEncoder};
