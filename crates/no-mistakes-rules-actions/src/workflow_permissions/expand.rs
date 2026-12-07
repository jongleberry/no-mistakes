use super::{PermissionLevel, PermissionSpec, PERMISSION_SCOPES};
use std::collections::BTreeMap;

/// Expand a spec into an explicit scope → level map. Every explicit spec also
/// gets the non-configurable `metadata: read` that GitHub always grants.
pub(super) fn expand(spec: &PermissionSpec) -> BTreeMap<String, PermissionLevel> {
    match spec {
        PermissionSpec::ReadAll => with_metadata(all_scopes(PermissionLevel::Read)),
        PermissionSpec::WriteAll => with_metadata(all_scopes(PermissionLevel::Write)),
        PermissionSpec::Empty => with_metadata(BTreeMap::new()),
        PermissionSpec::Map(scopes) => with_metadata(scopes.clone()),
        // `Unspecified` is handled by the caller before reaching expand.
        PermissionSpec::Unspecified => BTreeMap::new(),
    }
}

/// GitHub always grants `metadata: read` (it cannot be removed), so include it
/// unless the spec already set it explicitly.
fn with_metadata(
    mut scopes: BTreeMap<String, PermissionLevel>,
) -> BTreeMap<String, PermissionLevel> {
    scopes
        .entry("metadata".to_string())
        .or_insert(PermissionLevel::Read);
    scopes
}

/// Scopes that only support `write`/`none` (never `read`): under `read-all`
/// they are omitted rather than reported with an impossible `read` level.
const WRITE_ONLY_SCOPES: &[&str] = &["id-token"];

/// Scopes that only support `read`/`none` (never `write`): under `write-all`
/// they are capped at `read`, which is what GitHub grants.
const READ_ONLY_SCOPES: &[&str] = &["models", "vulnerability-alerts"];

fn all_scopes(level: PermissionLevel) -> BTreeMap<String, PermissionLevel> {
    PERMISSION_SCOPES
        .iter()
        .filter_map(|scope| {
            if level == PermissionLevel::Read && WRITE_ONLY_SCOPES.contains(scope) {
                return None;
            }
            let effective = if level == PermissionLevel::Write && READ_ONLY_SCOPES.contains(scope) {
                PermissionLevel::Read
            } else {
                level
            };
            Some((scope.to_string(), effective))
        })
        .collect()
}

/// GitHub's documented restricted default token (the exact set depends on
/// repository settings; this is the conservative read-only baseline).
pub(super) fn assumed_default_scopes() -> BTreeMap<String, PermissionLevel> {
    BTreeMap::from([
        ("contents".to_string(), PermissionLevel::Read),
        ("metadata".to_string(), PermissionLevel::Read),
        ("packages".to_string(), PermissionLevel::Read),
    ])
}

#[cfg(test)]
mod tests;
