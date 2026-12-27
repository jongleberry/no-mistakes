//! Per-function risk scoring over prepared complexity and LCOV executable lines.

mod baseline;
mod ceiling;
mod coverage;
mod evaluate;
mod finding;
mod options;
pub mod profiles;

pub use baseline::{parse_crap_baseline_json, CrapBaseline};
pub use coverage::LineCoverage;
pub use evaluate::{evaluate, evaluate_with_diagnostic_filter, EvaluateRequest};
pub use options::{CompiledCrapOptions, CrapRuleOptions, CrapScope, UnknownCoverage};

pub const RULE_ID: &str = "crap";
