//! Token-based duplication detection for prepared JavaScript and TypeScript.

mod detect;
mod tokens;

pub use detect::{detect, CloneMatch, CloneSpan, DuplicationSource};
pub use tokens::{collect_tokens, SourceToken};
