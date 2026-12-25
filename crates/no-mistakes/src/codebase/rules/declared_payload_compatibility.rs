//! Directional compatibility of explicitly selected JSON Schema declarations.
//! This checks declarations, not whether runtime endpoints adopt those schemas.
use no_mistakes_rule_kernel::finding::RuleFinding;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

mod compare;
mod document;
mod effort;
mod grammar;
mod low;
mod numeric;
mod references;
mod schema;

#[cfg(test)]
#[path = "declared_payload_compatibility/probe_tests.rs"]
mod probe;
#[cfg(not(test))]
#[path = "declared_payload_compatibility/probe_disabled.rs"]
mod probe;

pub use effort::diagnostics_with_files_and_sources;

pub const RULE_ID: &str = "declared-payload-compatibility";

/// Options for a configured declaration compatibility rule.
#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeclaredPayloadCompatibilityOptions {
    #[serde(default)]
    pub contracts: Vec<DeclaredPayloadContract>,
}

/// Each producer schema must be a subset of its consumer schema.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeclaredPayloadContract {
    pub name: String,
    pub producer: DeclaredPayloadSchema,
    pub consumer: DeclaredPayloadSchema,
}

/// A root-relative visible JSON document and optional RFC 6901 pointer.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeclaredPayloadSchema {
    pub file: String,
    #[serde(default)]
    pub pointer: String,
}

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    check_with_files_and_sources(root, config, files, &super::source_store_for_files(files))
}

pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    // The filesystem compatibility boundary applies suppression in its caller.
    Ok(diagnostics_with_files_and_sources(root, config, files, sources, true)?.findings)
}

type Failure = (String, String);

fn check_contract(
    root: &Path,
    contract: &DeclaredPayloadContract,
    allowed: &BTreeSet<String>,
    sources: &SourceStore,
    documents: &document::Documents,
) -> std::result::Result<low::Outcome, Failure> {
    let [producer, consumer] = read_both(root, contract, allowed, sources, documents)?;
    judge(contract, producer.get(), consumer.get())
}

/// Load both sides first, so one side's unsupported form cannot hide the
/// other side's broken document.
fn read_both(
    root: &Path,
    contract: &DeclaredPayloadContract,
    allowed: &BTreeSet<String>,
    sources: &SourceStore,
    documents: &document::Documents,
) -> std::result::Result<[references::Selected; 2], Failure> {
    if contract.name.trim().is_empty() {
        return Err((
            contract.producer.file.clone(),
            "unproven: name must be nonempty".into(),
        ));
    }
    let load = |side: &str, reference: &DeclaredPayloadSchema| {
        references::load(root, reference, allowed, sources, documents)
            .map_err(|error| (reference.file.clone(), format!("unproven {side}: {error}")))
    };
    Ok([
        load("producer", &contract.producer)?,
        load("consumer", &contract.consumer)?,
    ])
}

/// Invalid shapes of the keywords this rule reads fail. Forms `schema::parse`
/// cannot compare — including invalid unread keywords or `anyOf`/`$defs` —
/// are unanalyzable, so the policy decides them.
fn judge(
    contract: &DeclaredPayloadContract,
    producer: &serde_json::Value,
    consumer: &serde_json::Value,
) -> std::result::Result<low::Outcome, Failure> {
    let sides = [
        ("producer", &contract.producer, producer),
        ("consumer", &contract.consumer, consumer),
    ];
    for (side, reference, value) in sides {
        if let Some(error) = grammar::invalid(value, "$", 0) {
            return Err((reference.file.clone(), format!("unproven {side}: {error}")));
        }
    }
    let mut schemas = Vec::with_capacity(sides.len());
    for (side, reference, value) in sides {
        match schema::parse(value, "$", 0) {
            Ok(schema) => schemas.push(schema),
            Err(error) => {
                return Ok(low::Outcome::Unanalyzable {
                    file: reference.file.clone(),
                    reason: format!("unproven {side}: {error}"),
                })
            }
        }
    }
    compare::subset(&schemas[0], &schemas[1], "$").map_err(|error| {
        (
            contract.producer.file.clone(),
            format!(
                "incompatible with {}{}: {error}",
                contract.consumer.file, contract.consumer.pointer
            ),
        )
    })?;
    Ok(low::Outcome::Proven)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod effort_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
