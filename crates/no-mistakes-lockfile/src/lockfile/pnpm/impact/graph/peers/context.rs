use super::{PnpmLocator, Value};
use std::collections::BTreeSet;

// A patch hash is part of the package identity. Only cancel matching modifiers.
pub(super) fn modifiers(suffix: &str) -> impl Iterator<Item = &str> {
    suffix
        .split(['(', ')'])
        .filter(|part| !part.is_empty() && !part.contains('@'))
}

// Keep the exact context for graph traversal. Compare individual bindings so
// nested contexts do not turn an unchanged enclosing peer into a seed.
pub(super) fn bindings(context: &str) -> Option<BTreeSet<(&str, &str)>> {
    context
        .split(['(', ')'])
        .filter(|part| part.contains('@'))
        .map(|part| {
            let (name, version) = part.rsplit_once('@')?;
            (!name.is_empty() && !version.is_empty()).then_some((name, version))
        })
        .collect()
}

pub(super) fn equivalent(
    a: &PnpmLocator,
    left: &[Value],
    b: &PnpmLocator,
    right: &[Value],
) -> bool {
    normalized(a, left) == normalized(b, right)
}

fn normalized(key: &PnpmLocator, records: &[Value]) -> Vec<Value> {
    let peers = bindings(&key.peer_context).unwrap_or_default();
    let mut records = records.to_vec();
    for record in &mut records {
        for field in ["dependencies", "optionalDependencies"] {
            let Some(deps) = record.get_mut(field).and_then(Value::as_mapping_mut) else {
                continue;
            };
            for (name, value) in deps {
                let (Some(name), Some(version)) = (name.as_str(), value.as_str()) else {
                    continue;
                };
                let (base, suffix) = version.split_at(version.find('(').unwrap_or(version.len()));
                if peers.contains(&(name, base)) {
                    *value = Value::Null;
                } else if !suffix.is_empty() && bindings(suffix).is_some() {
                    *value = Value::String(base.into());
                }
            }
        }
    }
    records
}
