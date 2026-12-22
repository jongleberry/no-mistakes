//! Per-function McCabe cyclomatic complexity for TS/JS (`oxc`), Rust, C# and Swift.

#![deny(clippy::redundant_clone)]

pub mod duplication;
pub mod model;
pub mod native;
pub mod rust;
pub mod ts;

pub use model::{ComplexityOptions, DeclarationSpan, FunctionComplexity};
pub use rust::{
    collect_rust_complexity, collect_rust_complexity_from_file, collect_rust_complexity_report,
    collect_rust_complexity_report_at, RustComplexityReport,
};
pub use ts::collect_ts_complexity;
pub use ts::declarations::collect_ts_declarations;
