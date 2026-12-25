//! Per-function cyclomatic complexity rule options and evaluation.

mod baseline;
mod evaluate;
mod options;
mod stale;
mod total;

pub use baseline::{parse_complexity_baseline, ComplexityBaseline};
pub use evaluate::{evaluate, evaluate_with_disabled_files, EvaluateRequest, FileComplexityInput};
pub use options::{
    BaselineRows, CompiledComplexityOptions, ComplexityRuleOptions, FolderThreshold,
    DEFAULT_MAX_COMPLEXITY, RULE_ID,
};
