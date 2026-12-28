mod comparison;
#[doc(hidden)]
pub mod extract;
mod extraction_completeness;
mod locate;
#[doc(hidden)]
pub mod low;
mod markdown;
mod options;
mod scan;
mod yaml;

use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;

pub use scan::{scan, ScanInput};
pub const RULE_ID: &str = "finite-set-consistency";
pub const TS_CALL_FIRST_STRING_ARGUMENT: &str = "ts-call-first-string-argument";

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub sets: Vec<SetSpec>,
    pub comparisons: Vec<Comparison>,
}

#[derive(Clone, Deserialize, Default)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct SetSpec {
    pub name: String,
    pub file: String,
    pub kind: String,
    pub target: String,
    pub property: String,
    pub ignore_null: bool,
    pub variant: Option<Variant>,
    pub pattern: String,
    pub key: String,
    pub min_size: usize,
    pub strip_prefix: String,
    pub exclude_values: std::collections::BTreeSet<String>,
    pub exclude_prefix: String,
}

#[derive(Debug, Clone, Deserialize, Ord, PartialOrd, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Variant {
    pub property: String,
    pub value: String,
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Comparison {
    pub left: String,
    pub right: String,
    pub mode: String,
    pub message: Option<String>,
}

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
pub use facts::{CallFacts, FiniteSetInputs, LiteralFacts, LiteralSet, Target};
#[cfg(test)]
mod extractor_tests;
#[cfg(test)]
mod locate_tests;
