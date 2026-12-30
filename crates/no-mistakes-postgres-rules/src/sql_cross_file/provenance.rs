use super::validators::is_finite_validator;
use super::SqlCall;
use crate::sql_cross_file::prepared::Facts;
use crate::sql_cross_file::prepared::Graph;
use no_mistakes_ts_facts::extract::{
    unique_closed_collection, ImportedBindingKind, RegistryKind, ValueCall, ValueExpression,
};
use std::collections::BTreeSet;
use std::path::Path;

mod alias_templates;
#[cfg(test)]
mod alias_templates_tests;
pub use alias_templates::DetachedTemplateBinds;
mod binding_tag;
mod classification;
mod classification_calls;
use classification::{classify, classify_value};
mod text_tag;
pub use text_tag::is_text_tag;
mod bindings;
mod validated;
pub use validated::IdentifierReturns;
mod env;
mod identifier_holes;
mod identifier_positions;
mod interpolations;
mod outside;
mod search;
pub use bindings::{literal_array, Bindings};
pub use env::is_process_specifier;
use env::{env_from_chain, env_key, process_env_key};
pub use identifier_positions::{
    delimit_markers as delimit_identifier_markers, execution_identifier_positions,
    identifier_status, scans_identifier,
};

pub use interpolations::interpolations;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Provenance {
    UnresolvedHelper,
    ProcessEnv(String),
    Reference {
        name: String,
        scope: usize,
        offset: u32,
        members: Vec<String>,
    },
    Namespace {
        local: String,
        exported: String,
        members: Vec<String>,
    },
}

pub fn identifier_sources<'a>(
    graph: &dyn Graph,
    facts: &'a dyn Facts,
    call: &SqlCall<'_>,
    bindings: &Bindings<'a>,
) -> BTreeSet<Provenance> {
    if let Some((holes, outside_holes)) = identifier_holes::split(facts, call, bindings) {
        let mut out = BTreeSet::new();
        for hole in holes {
            classify(graph, facts, &call.file, hole, &mut out, bindings);
        }
        outside::retain(graph, facts, call, bindings, &outside_holes, &mut out);
        return out;
    }
    let mut out = interpolations(graph, facts, call, bindings);
    for hole in identifier_holes::tagged_outside(facts, call) {
        outside::release(graph, facts, call, bindings, hole, &mut out);
    }
    out
}

pub fn is_process_env(expr: &ValueExpression) -> bool {
    process_env_key(expr).is_some()
}

mod helpers;
mod returned_template;
use helpers::{contains, named_provenance, value_call_at};

#[cfg(test)]
#[path = "provenance/coverage_boundary_tests.rs"]
mod coverage_boundary_tests;
#[cfg(test)]
mod tests;
