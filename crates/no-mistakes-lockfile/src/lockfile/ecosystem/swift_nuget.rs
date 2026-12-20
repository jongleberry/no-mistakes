use super::super::{ResolutionKind, ResolvedPackage};
use crate::keyed_diff::nuget_entries;
use crate::swift_resolved::{parse_resolved_pins, SwiftResolvedDiagnostic};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NugetLockValidationError {
    Malformed,
    UnsupportedSchema,
}

pub(crate) fn parse_swift(content: &str) -> Vec<ResolvedPackage> {
    parse_swift_checked(content).unwrap_or_default()
}

pub(crate) fn parse_swift_checked(
    content: &str,
) -> Result<Vec<ResolvedPackage>, SwiftResolvedDiagnostic> {
    let pins = parse_resolved_pins(content)?;
    Ok(pins
        .into_iter()
        .map(|pin| {
            let kind = match pin.kind.as_str() {
                "registry" => ResolutionKind::Registry,
                "remoteSourceControl" => ResolutionKind::Git,
                _ => ResolutionKind::Other,
            };
            let fingerprint =
                serde_json::to_string(&(&pin.location, &pin.revision, &pin.branch, &pin.checksum))
                    .expect("string tuple serializes");
            ResolvedPackage {
                name: pin.identity,
                version: pin.version,
                fingerprint,
                kind,
            }
        })
        .collect())
}

pub(crate) fn parse_nuget(content: &str) -> Vec<ResolvedPackage> {
    parse_nuget_checked(content).unwrap_or_default()
}

pub(crate) fn parse_nuget_checked(
    content: &str,
) -> Result<Vec<ResolvedPackage>, NugetLockValidationError> {
    let root: Value =
        serde_json::from_str(content).map_err(|_| NugetLockValidationError::Malformed)?;
    let entries = nuget_entries(&root).map_err(|_| NugetLockValidationError::UnsupportedSchema)?;
    Ok(entries
        .into_iter()
        .map(|(key, value)| {
            let kind = if value.get("type").and_then(Value::as_str) == Some("Project") {
                ResolutionKind::Workspace
            } else {
                ResolutionKind::Registry
            };
            let version = value
                .get("resolved")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let fingerprint = canonical_json(&value);
            ResolvedPackage {
                name: key,
                version,
                fingerprint,
                kind,
            }
        })
        .collect())
}

fn canonical_json(value: &Value) -> String {
    let mut out = String::new();
    write_canonical_json(value, &mut out);
    out
}

fn write_canonical_json(value: &Value, out: &mut String) {
    match value {
        Value::Object(map) => {
            let mut entries: Vec<_> = map.iter().collect();
            entries.sort_unstable_by_key(|(key, _)| *key);
            out.push('{');
            for (index, (key, val)) in entries.into_iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                out.push_str(&serde_json::to_string(key).expect("string serializes"));
                out.push(':');
                write_canonical_json(val, out);
            }
            out.push('}');
        }
        Value::Array(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_canonical_json(item, out);
            }
            out.push(']');
        }
        scalar => {
            out.push_str(&serde_json::to_string(scalar).expect("JSON scalar serializes"));
        }
    }
}

#[cfg(test)]
mod tests;
