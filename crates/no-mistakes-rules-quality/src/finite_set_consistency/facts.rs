use super::{LiteralSet, Target};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_ts_analysis::call_sites::CallSiteFact;
use std::{path::Path, sync::Arc};

pub struct CallFacts<'a> {
    pub covered: bool,
    pub parse_error: Option<&'a str>,
    pub call_sites: &'a [CallSiteFact],
}

pub struct LiteralFacts<'a> {
    pub error: Option<(usize, &'a str)>,
    pub set: Option<&'a LiteralSet>,
}

pub trait FiniteSetInputs {
    fn read_path(&self, path: &Path) -> Result<Arc<str>, Arc<std::io::Error>>;
    fn parse_yaml_path(&self, path: &Path) -> Result<Arc<serde_yaml::Value>, String>;
    fn parse_json_path(&self, path: &Path) -> Result<Arc<serde_json::Value>, String>;
    fn calls(&self, path: &Path) -> Option<CallFacts<'_>>;
    fn literal_set(&self, path: &Path, key: &Target) -> Option<LiteralFacts<'_>>;
    fn suppress(&self, root: &Path, findings: &mut Vec<RuleFinding>);
    fn record_extraction(&self);
}
