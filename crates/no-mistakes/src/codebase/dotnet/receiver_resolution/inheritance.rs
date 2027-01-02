use super::type_name::{project_visible, resolve_type_name_in_scope};
use super::{cached_file_scope, MemberTargets, ReceiverMatch, TypeResolution};
use crate::codebase::dotnet::csharp_declarations::{MemberDecl, MemberSignature};
use crate::codebase::dotnet::{DotnetFactMap, DotnetFileFacts};
use crate::codebase::native_contracts::TypePart;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) fn member_targets<'a>(
    facts: &DotnetFactMap,
    declaration: &Path,
    member: &'a str,
    owners: &BTreeSet<String>,
) -> MemberTargets<'a> {
    let identities: BTreeSet<String> = owners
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
    let signatures = facts
        .files
        .get(declaration)
        .and_then(|file| {
            file.visibility.member_decls.get(member).map(|decls| {
                decls
                    .iter()
                    .filter(|decl| {
                        file.visibility
                            .contracts
                            .get(decl.contract_index)
                            .is_some_and(|part| identities.contains(&part.identity))
                    })
                    .map(|decl| decl.signature.clone())
                    .collect()
            })
        })
        .unwrap_or_default();
    MemberTargets {
        member,
        identities,
        signatures,
    }
}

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
// file need not import the base namespace. A diamond visits each type once
// per certainty level so a definite path beats an uncertain one.
fn inherited(
    facts: &DotnetFactMap,
    source: &DotnetFileFacts,
    targets: &MemberTargets<'_>,
    receiver: &str,
) -> ReceiverMatch {
    let scope = cached_file_scope(facts, source);
    let mut pending = vec![(receiver.to_owned(), false, false)];
    let mut seen: BTreeMap<String, bool> = BTreeMap::new();
    let mut result = ReceiverMatch::No;
    while let Some((identity, via_class, uncertain)) = pending.pop() {
        if seen
            .get(&identity)
            .is_some_and(|&prev| !prev || uncertain)
        {
            continue;
        }
        seen.insert(identity.clone(), uncertain);
        let parts = parts(facts, &scope, &identity);
        // A class doesn't acquire ordinary members from its interfaces.
        // A derived interface does inherit their default implementations.
        if via_class && parts.iter().any(|(_, _, part)| part.contract) {
            continue;
        }
        if targets.identities.contains(&identity) {
            if !uncertain {
                return ReceiverMatch::Definite;
            }
            result = ReceiverMatch::Possible;
            continue;
        }
        let non_overrides: Vec<&MemberDecl> = parts
            .iter()
            .flat_map(|(file, index, _)| {
                file.visibility
                    .member_decls
                    .get(targets.member)
                    .into_iter()
                    .flatten()
                    .filter(move |decl| decl.contract_index == *index && !decl.is_override)
            })
            .collect();
        let next_uncertain = if non_overrides.is_empty() {
            uncertain
        } else if surely_hides(&non_overrides, &targets.signatures) {
            // A public member with the same parameter list (with or without `new`)
            // or a public property hides the base member for outside callers.
            continue;
        } else {
            // Overloads, unreadable signatures, or non-public hiding (such as
            // `protected new`) keep walking and report possible callers.
            true
        };
        for (file, _, part) in parts {
            for base in &part.bases {
                let Some(parent) = resolve_base(facts, file, part, base) else {
                    result = ReceiverMatch::Possible;
                    continue;
                };
                pending.push((parent, !part.contract, next_uncertain));
            }
        }
    }
    result
}

fn surely_hides(non_overrides: &[&MemberDecl], target_signatures: &BTreeSet<MemberSignature>) -> bool {
    let public_decls: Vec<_> = non_overrides.iter().filter(|decl| decl.public).collect();
    if public_decls
        .iter()
        .any(|decl| decl.signature == MemberSignature::Property)
    {
        return true;
    }
    if target_signatures.is_empty() {
        return false;
    }
    target_signatures.iter().all(|sig| {
        *sig != MemberSignature::Unreadable
            && public_decls.iter().any(|decl| decl.signature == *sig)
    })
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
