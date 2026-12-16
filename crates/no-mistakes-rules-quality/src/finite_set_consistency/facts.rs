use super::SetSpec;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_ts_analysis::call_sites::CallSiteFact;
use std::{collections::BTreeSet, path::Path, sync::Arc};

#[derive(Debug, Default, Clone)]
pub struct LiteralSet {
    pub line: usize,
    pub values: BTreeSet<String>,
    pub unsupported: BTreeSet<usize>,
}

#[derive(Debug, Clone, Ord, PartialOrd, Eq, PartialEq)]
pub enum Target {
    Alias(String),
    Object(String),
}

impl SetSpec {
    pub fn literal_key(&self) -> Option<Target> {
        match self.kind.as_str() {
            "ts-literal-union" => Some(Target::Alias(self.target.clone())),
            "ts-const-object-values" => Some(Target::Object(self.target.clone())),
            _ => None,
        }
    }
}

pub struct CallFacts<'a> {
    pub covered: bool,
    pub parse_error: Option<&'a str>,
    pub call_sites: &'a [CallSiteFact],
}

pub struct LiteralFacts<'a> {
    pub error: Option<&'a str>,
    pub set: Option<&'a LiteralSet>,
}

pub trait FiniteSetInputs {
    fn read_path(&self, path: &Path) -> Result<Arc<str>, Arc<std::io::Error>>;
    fn parse_yaml_path(&self, path: &Path) -> Result<Arc<serde_yaml::Value>, String>;
    fn calls(&self, path: &Path) -> Option<CallFacts<'_>>;
    fn literal_set(&self, path: &Path, key: &Target) -> Option<LiteralFacts<'_>>;
    fn suppress(&self, root: &Path, findings: &mut Vec<RuleFinding>);
    fn record_extraction(&self);
}
