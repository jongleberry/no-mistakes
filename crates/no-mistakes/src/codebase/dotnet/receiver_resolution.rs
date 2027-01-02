mod chain;
mod factory;
mod type_name;

use super::type_model::DotnetReceiver;
use super::{DotnetFactMap, DotnetFileFacts};
use std::collections::BTreeSet;
use std::path::Path;
pub(crate) use type_name::cached_file_scope;
use type_name::{resolve_type_name, resolve_type_name_in_type};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReceiverMatch {
    Definite,
    Possible,
    No,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct TypeResolution {
    pub(super) identities: BTreeSet<String>,
    pub(super) unknown: bool,
}

pub(crate) fn match_type_name_with_targets(
    facts: &DotnetFactMap,
    targets: &BTreeSet<String>,
    type_name: &str,
    source: &DotnetFileFacts,
) -> ReceiverMatch {
    if targets.is_empty() {
        return ReceiverMatch::Possible;
    }
    let resolved = resolve_type_name(facts, source, type_name);
    match_resolution(targets, &resolved)
}

pub(crate) fn match_receiver_with_targets(
    facts: &DotnetFactMap,
    targets: &BTreeSet<String>,
    receiver: &DotnetReceiver,
    source: &DotnetFileFacts,
) -> ReceiverMatch {
    if targets.is_empty() {
        return ReceiverMatch::Possible;
    }
    match receiver {
        DotnetReceiver::Unknown => ReceiverMatch::Possible,
        DotnetReceiver::Chain { root, path } => {
            let resolved = chain::resolve(facts, source, root, path);
            match_resolution(targets, &resolved)
        }
        DotnetReceiver::Factory {
            owner,
            method,
            awaited,
            arguments,
        } => {
            let resolved = factory::resolve(facts, source, owner, method, *awaited, arguments);
            match match_resolution(targets, &resolved) {
                ReceiverMatch::Definite => ReceiverMatch::Possible,
                result => result,
            }
        }
        DotnetReceiver::Member {
            owner,
            member,
            path,
            type_fallback,
        } => {
            let owner_identity = source.type_identities.get(owner).map(String::as_str);
            if let Some(initial) =
                owner_identity.and_then(|owner| resolve_member_type(facts, owner, member))
            {
                if path.is_empty() {
                    return match_resolution(targets, &initial);
                }
                let resolved = chain::resolve_path(facts, initial.as_ref().clone(), path);
                return match_resolution(targets, &resolved);
            }
            let initial = if *type_fallback {
                owner_identity.map_or_else(
                    || TypeResolution {
                        unknown: true,
                        ..Default::default()
                    },
                    |owner| resolve_type_name_in_type(facts, source, member, owner),
                )
            } else {
                TypeResolution {
                    unknown: true,
                    ..Default::default()
                }
            };
            let resolved = chain::resolve_path(facts, initial, path);
            match_resolution(targets, &resolved)
        }
    }
}

fn match_resolution(targets: &BTreeSet<String>, resolved: &TypeResolution) -> ReceiverMatch {
    let hits = resolved.identities.intersection(targets).count();
    if hits == 1 && resolved.identities.len() == 1 && !resolved.unknown {
        return ReceiverMatch::Definite;
    }
    if hits != 0 || resolved.unknown {
        return ReceiverMatch::Possible;
    }
    ReceiverMatch::No
}

pub(crate) fn target_identities(
    facts: &DotnetFactMap,
    declaration: &Path,
    owners: &BTreeSet<String>,
) -> BTreeSet<String> {
    owners
        .iter()
        .flat_map(|owner| {
            facts
                .type_declarations
                .get(owner)
                .into_iter()
                .flatten()
                .filter(|(path, _)| path == declaration)
                .map(|(_, declaration)| declaration.identity.clone())
        })
        .collect()
}

pub(super) fn resolve_member_type(
    facts: &DotnetFactMap,
    owner: &str,
    member: &str,
) -> Option<std::sync::Arc<TypeResolution>> {
    let cached = facts
        .resolved_member_types
        .get(owner)
        .and_then(|by_member| by_member.get(member).map(|entry| entry.value().clone()));
    if let Some(cached) = cached {
        return cached;
    }
    let resolved = facts
        .member_types
        .get(owner)
        .and_then(|by_member| by_member.get(member))
        .map(|entries| {
            let mut resolved = TypeResolution::default();
            for (member_file, type_name) in entries {
                let Some(member_source) = facts.files.get(member_file) else {
                    resolved.unknown = true;
                    continue;
                };
                let step = resolve_type_name(facts, member_source, type_name);
                resolved.identities.extend(step.identities);
                resolved.unknown |= step.unknown;
            }
            std::sync::Arc::new(resolved)
        });
    facts
        .resolved_member_types
        .entry(owner.to_string())
        .or_default()
        .insert(member.to_string(), resolved.clone());
    resolved
}
