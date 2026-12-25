use super::{JobOptionEvidence, RetentionEvidence};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PassthroughKind {
    /// The caller's `defaultJobOptions` replace those of the body.
    OptionsAfterDefaults,
    /// The caller's `defaultJobOptions` are spread into those of the body.
    MergeIntoDefaults,
}

/// The parameter that can change the defaults the body sets.
#[derive(Debug, Clone)]
pub struct Passthrough {
    pub index: usize,
    pub kind: PassthroughKind,
    /// The value of a parameter that the call leaves out.
    pub when_absent: Option<FactoryArgOptions>,
    /// The value of a destructured `defaultJobOptions` that the call does not set.
    pub member_default: Option<JobOptionEvidence>,
    /// What the body sets after it merges the caller's defaults.
    pub after: RetentionEvidence,
}

#[derive(Debug, Clone)]
pub struct FactoryBodyDefaults {
    pub evidence: JobOptionEvidence,
    pub passthrough: Option<Passthrough>,
}

impl FactoryBodyDefaults {
    /// The body does something with the options that is not followed.
    pub fn unread() -> Self {
        Self {
            evidence: JobOptionEvidence::open(),
            passthrough: None,
        }
    }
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
    /// Calls whose defaults all stand at the `new Queue(...)` of the factory, which
    /// is judged there.
    pub body_only: HashSet<u32>,
}
