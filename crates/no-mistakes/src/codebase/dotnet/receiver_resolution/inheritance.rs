use super::type_name::{project_visible, resolve_type_name_in_scope};
use super::{cached_file_scope, MemberTargets, ReceiverMatch, TypeResolution};
use crate::codebase::dotnet::{DotnetFactMap, DotnetFileFacts};
use crate::codebase::native_contracts::TypePart;
use std::collections::BTreeSet;
use std::path::PathBuf;

pub(super) fn match_resolution(
    facts: &DotnetFactMap,
    source: &DotnetFileFacts,
    targets: &MemberTargets<'_>,
    resolved: &TypeResolution,
) -> ReceiverMatch {
    if resolved.unknown {
        return ReceiverMatch::Possible;
    }
    if resolved.identities.is_empty() {
        return ReceiverMatch::No;
    }
    for identity in &resolved.identities {
        let result = if targets.identities.contains(identity) {
            ReceiverMatch::Definite
        } else {
            inherited(facts, source, targets, identity)
        };
        if result != ReceiverMatch::No {
            return if resolved.identities.len() == 1 {
                result
            } else {
                ReceiverMatch::Possible
            };
        }
    }
    ReceiverMatch::No
}

// Follow the base list in the scope of the part that wrote it. The receiver
// file need not import the base namespace. A diamond visits each type once.
fn inherited(
    facts: &DotnetFactMap,
    source: &DotnetFileFacts,
    targets: &MemberTargets<'_>,
    receiver: &str,
) -> ReceiverMatch {
    let scope = cached_file_scope(facts, source);
    let mut pending = vec![(receiver.to_owned(), false)];
    let mut seen = BTreeSet::new();
    let mut result = ReceiverMatch::No;
    while let Some((identity, via_class)) = pending.pop() {
        if !seen.insert(identity.clone()) {
            continue;
        }
        let parts = parts(facts, &scope, &identity);
        // A class doesn't acquire ordinary members from its interfaces.
        // A derived interface does inherit their default implementations.
        if via_class && parts.iter().any(|(_, _, part)| part.contract) {
            continue;
        }
        if targets.identities.contains(&identity) {
            return ReceiverMatch::Definite;
        }
        // An override still depends on the base signature. A new declaration
        // in any partial part cuts off lookup through this type.
        if parts.iter().any(|(file, index, _)| {
            file.visibility
                .non_overrides
                .get(targets.member)
                .is_some_and(|owners| owners.contains(index))
        }) {
            continue;
        }
        for (file, _, part) in parts {
            for base in &part.bases {
                let Some(parent) = resolve_base(facts, file, part, base) else {
                    result = ReceiverMatch::Possible;
                    continue;
                };
                pending.push((parent, !part.contract));
            }
        }
    }
    result
}

fn resolve_base(
    facts: &DotnetFactMap,
    file: &DotnetFileFacts,
    part: &TypePart,
    base: &str,
) -> Option<String> {
    let (name, arity) = base.rsplit_once('`')?;
    let resolved = resolve_type_name_in_scope(facts, file, name, Some(&part.identity));
    let mut candidates = resolved
        .identities
        .into_iter()
        .filter(|id| id.rsplit_once('`').is_some_and(|(_, a)| a == arity));
    let first = candidates.next()?;
    candidates.next().is_none().then_some(first)
}

fn parts<'a>(
    facts: &'a DotnetFactMap,
    scope: &BTreeSet<PathBuf>,
    identity: &str,
) -> Vec<(&'a DotnetFileFacts, usize, &'a TypePart)> {
    facts
        .type_parts
        .get(identity)
        .into_iter()
        .flatten()
        .filter_map(|(path, index)| {
            let file = &facts.files[path];
            let part = &file.visibility.contracts[*index];
            project_visible(facts, path, scope).then_some((file, *index, part))
        })
        .collect()
}
