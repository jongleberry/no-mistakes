use no_mistakes_rule_kernel::baseline::BaselineIndex;
use std::collections::BTreeSet;

pub struct PatchEvaluationContext<'a> {
    pub file: &'a str,
    pub added: &'a BTreeSet<u32>,
    pub min: u32,
    pub baseline: &'a BaselineIndex,
    pub message: Option<&'a str>,
    pub reconciled: &'a BTreeSet<u32>,
}
