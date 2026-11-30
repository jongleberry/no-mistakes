//! Token-based duplication detection for prepared JavaScript and TypeScript.

mod detect;
mod tokens;

pub use cpd_core::detect::MIN_GAP_SIMILARITY;
pub use detect::{detect, detect_selected, CloneMatch, CloneSpan, DuplicationSource};
pub use tokens::{collect_tokens, SourceToken};
