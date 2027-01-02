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

// A local was already resolved during extraction. A field (including one
// from another partial declaration) takes precedence over a static type.
pub(super) fn resolve_identifier(
    facts: &DotnetFactMap,
    source: &DotnetFileFacts,
    enclosing: Option<&str>,
    root: &str,
    alias: Option<&str>,
    path: &[String],
) -> TypeResolution {
    if let Some(initial) =
        enclosing.and_then(|owner| super::resolve_member_type(facts, owner, root))
    {
        return resolve_path(facts, (*initial).clone(), path);
    }
    let root = alias.unwrap_or(root);
    let mut prefix = root.to_string();
    let mut rest = path;
    loop {
        let mut resolved =
            super::type_name::resolve_type_name_in_scope(facts, source, &prefix, enclosing);
        if !resolved.identities.is_empty() {
            return resolve_static_path(facts, source, resolved, rest);
        }
        let Some((next, tail)) = rest.split_first() else {
            // Source lookup above wins. A fully qualified framework type is
            // readable even when there is no declaration in the source index.
            if super::super::csharp_invocations::framework_type(&prefix) {
                return resolved;
            }
            // A bare type such as Console can be external. An unresolved
            // dotted prefix can also be a value chain with unreadable type.
            resolved.unknown |=
                !path.is_empty() || !root.starts_with(|ch: char| ch.is_ascii_uppercase());
            return resolved;
        };
        prefix.push('.');
        prefix.push_str(next);
        rest = tail;
    }
}

fn resolve_static_path(
    facts: &DotnetFactMap,
    source: &DotnetFileFacts,
    mut current: TypeResolution,
    path: &[String],
) -> TypeResolution {
    for (i, member) in path.iter().enumerate() {
        if current.identities.iter().any(|owner| {
            facts
                .member_types
                .get(owner)
                .is_some_and(|types| types.contains_key(member))
        }) {
            return resolve_path(facts, current, &path[i..]);
        }
        let scope = super::cached_file_scope(facts, source);
        current.identities = facts
            .type_declarations
            .get(member)
            .into_iter()
            .flatten()
            .filter(|(file, decl)| {
                current
                    .identities
                    .contains(super::type_name::parent_identity(decl))
                    && super::type_name::project_visible(facts, file, &scope)
            })
            .map(|(_, decl)| decl.identity.clone())
            .collect();
        if current.identities.is_empty() {
            current.unknown = true;
            break;
        }
    }
    current
}

fn resolve_path(facts: &DotnetFactMap, initial: TypeResolution, path: &[String]) -> TypeResolution {
    let mut current = initial.identities;
    let mut unknown = initial.unknown;
    for member in path {
        // An external root is readable, but the type returned by its
        // unindexed member is not.
        if current.is_empty() {
            unknown = true;
            break;
        }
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
        unknown |= step_unknown;
        current = next;
    }
    TypeResolution {
        identities: current,
        unknown,
    }
}
