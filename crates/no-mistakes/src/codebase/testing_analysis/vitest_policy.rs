use crate::codebase::check_outcome::CheckFailure;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

#[derive(Default)]
pub struct Diagnostics {
    pub findings: Vec<RuleFinding>,
    pub incomplete: Vec<CheckFailure>,
    pub(crate) analysis_gaps: BTreeMap<CheckFailure, BTreeSet<PathBuf>>,
}
