mod comparison;
#[doc(hidden)]
pub mod extract;
mod extraction_completeness;
mod locate;
#[doc(hidden)]
pub mod low;
mod markdown;
mod scan;
mod yaml;

use no_mistakes_rule_kernel::finding::RuleFinding;

pub use no_mistakes_rule_kernel::finite_set::{
    Comparison, LiteralSet, Options, SetSpec, Target, Variant, RULE_ID,
    TS_CALL_FIRST_STRING_ARGUMENT,
};
pub use scan::{scan, ScanInput};

fn finding(
    set: &extract::ExtractedSet,
    comparison: &Comparison,
    fallback: String,
    value: &str,
) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: set.file.clone(),
        line: set.line,
        message: comparison.message.clone().unwrap_or(fallback),
        import: None,
        target: Some(value.to_string()),
    }
}

mod facts;
pub use facts::{CallFacts, FiniteSetInputs, LiteralFacts};
#[cfg(test)]
mod locate_tests;
