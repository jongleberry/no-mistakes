use super::Index;
use crate::codebase::dependencies::graph::dotnet_file_scope;
use crate::codebase::dotnet::{DotnetFactMap, DotnetFileFacts};
use crate::fx::FxHashMap;
use std::collections::BTreeSet;
use std::path::Path;

// A field belongs to one compilation and qualified partial type. Static
// overloads can yield several types, including a method type parameter.
type Field<'a> = (&'a Path, &'a str, &'a str);
type Factory<'a> = (&'a Path, &'a str, &'a str, bool);

pub(super) fn collect(facts: &DotnetFactMap, declaration: &Path, index: &mut Index) {
    use crate::codebase::dotnet::receiver_resolution::{
        match_type_name_with_targets, member_targets, ReceiverMatch,
    };

    let Some(target) = facts.files.get(declaration) else {
        return;
    };
    if target.member_owners.is_empty() {
        return;
    }
    let target_types: FxHashMap<_, _> = target
        .member_owners
        .iter()
        .map(|(name, owners)| {
            (
                name.as_str(),
                member_targets(facts, &target.path, name, owners),
            )
        })
        .collect();
    let mut fields = FxHashMap::<Field, Vec<&str>>::default();
    let mut returns = FxHashMap::<Factory, Vec<Option<&str>>>::default();
    for file in facts.files.values() {
        for unit in file.compilations(facts).map(|path| path.as_path()) {
            let v = &file.visibility;
            for (owner, method, awaited, ty) in &v.factory_returns {
                returns
                    .entry((unit, owner, method, *awaited))
                    .or_default()
                    .push(ty.as_deref());
            }
            for (id, name, ty) in &v.fields {
                fields
                    .entry((unit, &v.parts[id], name))
                    .or_default()
                    .push(ty);
            }
        }
    }
    for file in facts.files.values().filter(|file| file.path != declaration) {
        let mut in_scope = None;
        let mut record = |ty: &str, name: &str, retained: bool| {
            let receiver_matches = target.member_owners.get(name).is_some_and(|owners| {
                (owners.contains(ty) || facts.type_declarations.contains_key(ty))
                    && target_types.get(name).is_some_and(|targets| {
                        match_type_name_with_targets(facts, targets, ty, file) != ReceiverMatch::No
                    })
            });
            if !receiver_matches
                || !visible(facts, target, file, name)
                || !*in_scope.get_or_insert_with(|| {
                    let scope = dotnet_file_scope(facts, file);
                    target.compilations(facts).any(|p| scope.contains(p))
                })
            {
                return;
            }
            if retained {
                index.retained.insert(name.into());
            } else {
                index
                    .callers
                    .entry(name.into())
                    .or_default()
                    .insert(file.path.clone());
            }
        };
        let v = &file.visibility;
        for (ty, name) in &v.inferred {
            record(ty, name, false);
        }
        for (ty, name) in &v.retained {
            record(ty, name, true);
        }
        for unit in file.compilations(facts).map(|path| path.as_path()) {
            for (id, receiver, name) in &v.reads {
                let key: Field = (unit, &v.parts[id], receiver);
                for ty in fields.get(&key).into_iter().flatten() {
                    record(ty, name, false);
                }
            }
            for (owner, method, awaited, name, args) in &v.factory_reads {
                let key: Factory = (unit, owner, method, *awaited);
                for result in returns.get(&key).into_iter().flatten() {
                    if let Some(ty) = result {
                        record(ty, name, false);
                    } else {
                        for ty in args {
                            record(ty, name, false);
                        }
                    }
                }
            }
        }
    }
    collect_receiver_refs(facts, target, index);
}

fn collect_receiver_refs(facts: &DotnetFactMap, target: &DotnetFileFacts, index: &mut Index) {
    use crate::codebase::dotnet::receiver_resolution::{
        cached_file_scope, match_receiver_with_targets, match_type_name_with_targets,
        member_targets, ReceiverMatch,
    };
    let instance_names: BTreeSet<&str> = target
        .invocations
        .decls
        .iter()
        .filter(|declaration| !declaration.shape.extension)
        .map(|declaration| declaration.name.as_str())
        .collect();
    let extension_names: BTreeSet<&str> = target
        .invocations
        .decls
        .iter()
        .filter(|declaration| declaration.shape.extension)
        .map(|declaration| declaration.name.as_str())
        .collect();
    for (name, owners) in &target.member_owners {
        if extension_names.contains(name.as_str()) && !instance_names.contains(name.as_str()) {
            continue;
        }
        let targets = member_targets(facts, &target.path, name, owners);
        let direct_paths = facts.member_refs_by_member.get(name);
        let receiver_paths = facts.receiver_refs_by_member.get(name);
        let paths = direct_paths.into_iter().flatten().chain(
            receiver_paths
                .into_iter()
                .flatten()
                .filter(|path| direct_paths.is_none_or(|paths| !paths.contains(*path))),
        );
        for path in paths {
            let Some(file) = facts.files.get(path) else {
                continue;
            };
            let scope = cached_file_scope(facts, file);
            if file.path == target.path
                || !visible(facts, target, file, name)
                || !target.compilations(facts).any(|p| scope.contains(p))
            {
                continue;
            }
            let possible = file.member_refs.iter().any(|(receiver, member)| {
                member == name
                    && match_type_name_with_targets(facts, &targets, receiver, file)
                        == ReceiverMatch::Possible
            }) || file.receiver_refs.iter().any(|receiver_ref| {
                receiver_ref.member == *name
                    && match_receiver_with_targets(facts, &targets, &receiver_ref.receiver, file)
                        == ReceiverMatch::Possible
            });
            if possible {
                index
                    .callers
                    .entry(name.clone())
                    .or_default()
                    .insert(file.path.clone());
            }
        }
    }
}

fn visible(
    facts: &DotnetFactMap,
    target: &DotnetFileFacts,
    file: &DotnetFileFacts,
    name: &str,
) -> bool {
    target.visibility.members.get(name).is_none_or(|parts| {
        file.compilations(facts)
            .any(|unit| target.compilations(facts).any(|p| p == unit))
            && parts.iter().any(|id| {
                file.visibility
                    .parts
                    .values()
                    .any(|part| part == &target.visibility.parts[id])
            })
    })
}
