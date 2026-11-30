//! Per-function risk scoring over prepared complexity and LCOV executable lines.

mod coverage;
mod evaluate;
mod options;

pub use coverage::LineCoverage;
pub use evaluate::{evaluate, evaluate_with_diagnostic_filter, EvaluateRequest};
pub use options::{CompiledCrapOptions, CrapRuleOptions, CrapScope};

pub const RULE_ID: &str = "crap";
