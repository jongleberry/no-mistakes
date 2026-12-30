//! Directional compatibility of explicitly selected JSON Schema declarations.
//! This checks declarations, not whether runtime endpoints adopt those schemas.

use anyhow::Result;
use no_mistakes_core::codebase::rules::declared_payload_compatibility::{
    DeclaredPayloadCompatibilityOptions, DeclaredPayloadContract, DeclaredPayloadSchema,
};
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
use rayon::prelude::*;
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
#[path = "declared_payload_compatibility/probe_enabled.rs"]
mod probe;
#[cfg(not(test))]
#[path = "declared_payload_compatibility/probe_disabled.rs"]
mod probe;

pub use effort::diagnostics_with_files_and_sources;

pub const RULE_ID: &str =
    no_mistakes_core::codebase::rules::declared_payload_compatibility::RULE_ID;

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

#[cfg(test)]
mod effort_tests;
#[cfg(test)]
mod tests;
