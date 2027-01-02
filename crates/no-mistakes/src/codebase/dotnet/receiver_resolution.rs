mod chain;
mod factory;
mod imports;
pub(crate) use imports::ProjectImports;
mod type_name;

use super::type_model::DotnetReceiver;
use super::{DotnetFactMap, DotnetFileFacts};
use std::collections::BTreeSet;
use std::path::Path;
pub(crate) use type_name::cached_file_scope;
use type_name::resolve_type_name;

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

pub(crate) fn candidate_files<'a>(
    facts: &'a DotnetFactMap,
    name: &str,
) -> impl Iterator<Item = &'a DotnetFileFacts> {
    let direct = facts.member_refs_by_member.get(name);
    let receivers = facts.receiver_refs_by_member.get(name);
    direct
        .into_iter()
        .flatten()
        .chain(
            receivers
                .into_iter()
                .flatten()
                .filter(move |path| direct.is_none_or(|paths| !paths.contains(*path))),
        )
        .filter_map(|path| facts.files.get(path))
}

pub(crate) fn has_match(
    facts: &DotnetFactMap,
    file: &DotnetFileFacts,
    name: &str,
    targets: &BTreeSet<String>,
    expected: ReceiverMatch,
) -> bool {
    file.member_refs.iter().any(|(receiver, member)| {
        member == name && match_type_name_with_targets(facts, targets, receiver, file) == expected
    }) || file.receiver_refs.iter().any(|reference| {
        reference.member == name
            && match_receiver_with_targets(facts, targets, &reference.receiver, file) == expected
    })
}

fn match_receiver_with_targets(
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
            alias,
            path,
        } => {
            let enclosing = owner
                .and_then(|id| source.type_identities.get(&id))
                .map(String::as_str);
            let resolved =
                chain::resolve_identifier(facts, source, enclosing, member, alias.as_deref(), path);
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
