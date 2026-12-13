//! Per-function cyclomatic complexity rule options and evaluation.

mod evaluate;
mod options;
mod total;

pub use evaluate::{evaluate, EvaluateRequest, FileComplexityInput};
pub use options::{
    CompiledComplexityOptions, ComplexityRuleOptions, FolderThreshold, DEFAULT_MAX_COMPLEXITY,
    RULE_ID,
};
