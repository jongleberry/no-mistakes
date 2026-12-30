use super::{document::Documents, judge, read_both, DeclaredPayloadContract};
use no_mistakes_core::codebase::ts_source::SourceStore;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

#[derive(Debug)]
pub(super) enum Outcome {
    Proven,
    Unanalyzable { file: String, reason: String },
}

pub(super) fn check(
    root: &Path,
    contract: &DeclaredPayloadContract,
    allowed: &BTreeSet<String>,
    sources: &SourceStore,
    documents: &Documents,
) -> Result<Outcome, (String, String)> {
    // Both physical declarations load before policy may ignore nested shapes.
    // Invalid consumer JSON or an unavailable pointer remains a hard finding.
    let [producer, consumer] = read_both(root, contract, allowed, sources, documents)?;
    let producer = producer.get();
    let consumer = consumer.get();
    // Inspect immediate schema children only, before recursive normalization or
    // compatibility proof. This is a grammar boundary, not a validity claim.
    for (side, reference, value) in [
        ("producer", &contract.producer, producer),
        ("consumer", &contract.consumer, consumer),
    ] {
        if let Some(path) = nested_child(value) {
            return Ok(Outcome::Unanalyzable {
                file: reference.file.clone(),
                reason: format!(
                "unproven: {side} schema `{}{}` at {path} is unanalyzable at effort low; low supports scalar roots, flat objects with scalar properties, and root arrays with scalar items. Use effort max, or flatten both declarations and their actual payloads; selecting leaf pointers alone does not preserve parent constraints",
                reference.file, reference.pointer,
            ),
            });
        }
    }
    judge(contract, producer, consumer)
}

fn nested_child(value: &Value) -> Option<String> {
    match value.get("type").and_then(Value::as_str) {
        Some("object") => {
            value
                .get("properties")
                .and_then(Value::as_object)
                .and_then(|properties| {
                    properties
                        .iter()
                        .find(|(_, child)| container(child))
                        .map(|(name, _)| format!("$[{name:?}]"))
                })
        }
        Some("array") if value.get("items").is_some_and(container) => Some("$[]".into()),
        _ => None,
    }
}

fn container(value: &Value) -> bool {
    matches!(
        value.get("type").and_then(Value::as_str),
        Some("object" | "array")
    )
}
