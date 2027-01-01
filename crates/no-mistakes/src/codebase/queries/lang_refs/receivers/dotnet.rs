use super::Index;
use crate::codebase::dependencies::graph::dotnet_file_scope;
use crate::codebase::dotnet::{DotnetFactMap, DotnetFileFacts};
use std::collections::HashMap;
use std::path::Path;

// A field belongs to one compilation and qualified partial type. Static
// overloads can yield several types, including a method type parameter.
type Field<'a> = (&'a Path, &'a str, &'a str);
type Factory<'a> = (&'a Path, &'a str, &'a str, bool);

pub(super) fn collect(facts: &DotnetFactMap, declaration: &Path, index: &mut Index) {
    let Some(target) = facts.files.get(declaration) else {
        return;
    };
    let Some(project) = &target.project else {
        return;
    };
    if target.member_owners.is_empty() {
        return;
    }
    let mut fields = HashMap::<Field, Vec<&str>>::new();
    let mut returns = HashMap::<Factory, Vec<Option<&str>>>::new();
    for file in facts.files.values() {
        let Some(unit) = file.project.as_deref() else {
            continue;
        };
        let v = &file.visibility;
        for (owner, method, awaited, ty) in &v.static_returns {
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
    for file in facts.files.values().filter(|file| file.path != declaration) {
        let mut in_scope = None;
        let mut record = |ty: &str, name: &str, retained: bool| {
            if !target
                .member_owners
                .get(name)
                .is_some_and(|owners| owners.contains(ty))
                || !visible(target, file, name)
                || !*in_scope
                    .get_or_insert_with(|| dotnet_file_scope(facts, file).contains(project))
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
        let Some(unit) = file.project.as_deref() else {
            continue;
        };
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

fn visible(target: &DotnetFileFacts, file: &DotnetFileFacts, name: &str) -> bool {
    target.visibility.members.get(name).is_none_or(|parts| {
        file.project == target.project
            && parts.iter().any(|id| {
                file.visibility
                    .parts
                    .values()
                    .any(|part| part == &target.visibility.parts[id])
            })
    })
}
