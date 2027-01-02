mod chain;
mod inheritance;
mod type_name;

use super::type_model::DotnetReceiver;
use super::{DotnetFactMap, DotnetFileFacts};
use inheritance::match_resolution;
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

// Inference can supply speculative names from other files. A different
// spelling is evidence for inheritance only if the receiver itself resolves.
// Its base list may still be incomplete.
pub(crate) fn inferred_candidate(
    facts: &DotnetFactMap,
    targets: &MemberTargets<'_>,
    owners: &BTreeSet<String>,
    type_name: &str,
    source: &DotnetFileFacts,
) -> bool {
    let resolved = resolve_type_name(facts, source, type_name);
    (owners.contains(type_name) || !resolved.identities.is_empty())
        && (targets.identities.is_empty()
            || match_resolution(facts, source, targets, &resolved) != ReceiverMatch::No)
}

pub(crate) fn match_type_name_with_targets(
    facts: &DotnetFactMap,
    targets: &MemberTargets<'_>,
    type_name: &str,
    source: &DotnetFileFacts,
) -> ReceiverMatch {
    if targets.identities.is_empty() {
        return ReceiverMatch::Possible;
    }
    let resolved = resolve_type_name(facts, source, type_name);
    match_resolution(facts, source, targets, &resolved)
}

pub(crate) fn match_receiver_with_targets(
    facts: &DotnetFactMap,
    targets: &MemberTargets<'_>,
    receiver: &DotnetReceiver,
    source: &DotnetFileFacts,
) -> ReceiverMatch {
    if targets.identities.is_empty() {
        return ReceiverMatch::Possible;
    }
    match receiver {
        DotnetReceiver::Unknown => ReceiverMatch::Possible,
        DotnetReceiver::Chain { root, path } => {
            let resolved = chain::resolve(facts, source, root, path);
            match_resolution(facts, source, targets, &resolved)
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
                    return match_resolution(facts, source, targets, &initial);
                }
                let resolved = chain::resolve_path(facts, initial.as_ref().clone(), path);
                return match_resolution(facts, source, targets, &resolved);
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
            match_resolution(facts, source, targets, &resolved)
        }
    }
}

pub(crate) struct MemberTargets<'a> {
    member: &'a str,
    identities: BTreeSet<String>,
}

pub(crate) fn member_targets<'a>(
    facts: &DotnetFactMap,
    declaration: &Path,
    member: &'a str,
    owners: &BTreeSet<String>,
) -> MemberTargets<'a> {
    let identities = owners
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
        .collect();
    MemberTargets { member, identities }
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
            if resolved.identities.is_empty() {
                resolved.unknown = true;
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
