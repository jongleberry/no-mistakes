//! Request-owned secret syntax facts; inventory resolution stays in the rule.

mod document;
pub(crate) use document::Document;
mod inventory_locations;
mod references;
#[cfg(test)]
#[path = "secret_facts_tests.rs"]
mod tests;
mod workflow;
pub use inventory_locations::InventoryLocations;

use no_mistakes_rule_kernel::source_access::RuleSources;
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Default)]
pub struct SecretDocuments {
    pub workflows: BTreeMap<String, DocumentFacts>,
    pub actions: BTreeMap<String, DocumentFacts>,
}

#[derive(Default)]
pub struct DocumentFacts {
    pub references: Vec<Reference>,
    pub jobs: BTreeMap<String, Scope>,
    pub incomplete: Vec<(usize, String)>,
    pub composite: bool,
}

#[derive(Default)]
pub struct Scope {
    pub references: Vec<Reference>,
    pub environment: Environment,
    pub line: usize,
}

#[derive(Default)]
pub enum Environment {
    #[default]
    Repository,
    Named(String),
    Unknown,
}

pub struct Reference {
    pub name: Option<String>,
    pub line: usize,
}

pub fn collect(
    root: &Path,
    workflows: &super::ParsedWorkflowSet,
    actions: &super::ParsedWorkflowSet,
    sources: &(impl RuleSources + Sync),
) -> SecretDocuments {
    let gather = |documents: &super::ParsedWorkflowSet, action| {
        documents
            .documents
            .par_iter()
            .map(|entry| {
                let facts = match &entry.value {
                    Ok(value) => {
                        let source = match entry.source.clone() {
                            Some(source) => Ok(source),
                            None => sources.read_path(
                                &no_mistakes_invocation::RepoPath::resolve_os_path(
                                    root,
                                    &entry.path,
                                ),
                            ),
                        };
                        match source {
                            Ok(source) => workflow::collect(value, &source, action),
                            Err(error) => failed(error.to_string()),
                        }
                    }
                    Err(error) => failed(error.message.clone()),
                };
                (entry.path.clone(), facts)
            })
            .collect()
    };
    SecretDocuments {
        workflows: gather(workflows, false),
        actions: gather(actions, true),
    }
}

fn failed(message: String) -> DocumentFacts {
    DocumentFacts {
        incomplete: vec![(1, format!("document unavailable: {message}"))],
        ..Default::default()
    }
}
