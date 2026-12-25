use super::JobOptionEvidence;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PassthroughKind {
    OptionsAfterDefaults,
    MergeIntoDefaults,
}

#[derive(Debug, Clone)]
pub struct FactoryBodyDefaults {
    pub evidence: JobOptionEvidence,
    pub passthrough: Option<(usize, PassthroughKind)>,
}

#[derive(Debug, Clone)]
pub enum FactoryArgOptions {
    Absent,
    NonOptions,
    Open,
    Options {
        sets_defaults: bool,
        evidence: JobOptionEvidence,
    },
}

#[derive(Debug, Clone)]
pub struct FactoryCallRef {
    pub declaration: u32,
    pub unnamed: bool,
    pub callee: String,
    pub has_spread_arg: bool,
    pub arg_options: Vec<(usize, FactoryArgOptions)>,
    pub call_evidence: JobOptionEvidence,
}

#[derive(Debug, Default, Clone)]
pub struct FactoryDefaultsFacts {
    pub bodies: HashMap<String, FactoryBodyDefaults>,
    pub calls: Vec<FactoryCallRef>,
    pub resolved: HashMap<u32, JobOptionEvidence>,
}
