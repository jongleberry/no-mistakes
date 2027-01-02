use super::TypeResolution;
use crate::codebase::dotnet::{DotnetFactMap, DotnetFileFacts};
use std::collections::BTreeSet;

pub(super) fn resolve(
    facts: &DotnetFactMap,
    source: &DotnetFileFacts,
    root: &str,
    path: &[String],
) -> TypeResolution {
    resolve_path(facts, super::resolve_type_name(facts, source, root), path)
}

pub(super) fn resolve_path(
    facts: &DotnetFactMap,
    initial: TypeResolution,
    path: &[String],
) -> TypeResolution {
    let mut current = initial.identities;
    let mut unknown = initial.unknown;
    for member in path {
        let mut next = BTreeSet::new();
        let mut step_unknown = false;
        for identity in &current {
            let Some(resolved) = super::resolve_member_type(facts, identity, member) else {
                step_unknown = true;
                continue;
            };
            next.extend(resolved.identities.iter().cloned());
            step_unknown |= resolved.unknown;
        }
        if next.is_empty() {
            step_unknown = true;
        }
        unknown |= step_unknown;
        current = next;
    }
    TypeResolution {
        identities: current,
        unknown,
    }
}
