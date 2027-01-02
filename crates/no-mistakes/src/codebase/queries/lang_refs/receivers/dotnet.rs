use super::Index;
use crate::codebase::dotnet::{DotnetFactMap, DotnetFileFacts, PartialField};
use crate::fx::FxHashMap;
use std::path::Path;

mod read;
mod resolve;
use read::{in_file_scope, visible_legacy, ReadContext};

// A field belongs to one compilation and qualified partial type. Static
// overloads can yield several types, including a method type parameter.
type Field<'a> = (&'a Path, &'a str, &'a str);
type Factory<'a> = (&'a Path, &'a str, &'a str, bool);

pub(super) fn collect(facts: &DotnetFactMap, declaration: &Path, index: &mut Index) {
    let Some(target) = facts.files.get(declaration) else {
        return;
    };
    if target.member_owners.is_empty() {
        return;
    }
    let mut fields = FxHashMap::<Field, Vec<(&DotnetFileFacts, &PartialField)>>::default();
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
            for field in &v.fields {
                fields
                    .entry((unit, &v.parts[&field.owner_offset], &field.name))
                    .or_default()
                    .push((file, field));
            }
        }
    }
    let mut ctx = ReadContext {
        facts,
        target,
        fields: &fields,
        catalogs: FxHashMap::default(),
        globals: FxHashMap::default(),
    };
    for file in facts.files.values().filter(|file| file.path != declaration) {
        let mut in_scope = None;
        let v = &file.visibility;
        for (ty, name) in &v.inferred {
            record_possible(facts, target, file, &mut in_scope, ty, name, false, index);
        }
        for (ty, name) in &v.retained {
            record_possible(facts, target, file, &mut in_scope, ty, name, true, index);
        }
        for unit in file.compilations(facts).map(|path| path.as_path()) {
            for read in &v.reads {
                ctx.record_partial_read(unit, file, read, &mut in_scope, index);
            }
            for (owner, method, awaited, name, args) in &v.factory_reads {
                for result in returns
                    .get(&(unit, owner, method, *awaited))
                    .into_iter()
                    .flatten()
                {
                    if let Some(ty) = result {
                        record_possible(facts, target, file, &mut in_scope, ty, name, false, index);
                    } else {
                        for ty in args {
                            record_possible(
                                facts,
                                target,
                                file,
                                &mut in_scope,
                                ty,
                                name,
                                false,
                                index,
                            );
                        }
                    }
                }
            }
        }
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "local helper sharing scope cache"
)]
fn record_possible(
    facts: &DotnetFactMap,
    target: &DotnetFileFacts,
    file: &DotnetFileFacts,
    in_scope: &mut Option<bool>,
    ty: &str,
    name: &str,
    retained: bool,
    index: &mut Index,
) {
    if !target
        .member_owners
        .get(name)
        .is_some_and(|o| o.contains(ty))
        || !visible_legacy(facts, target, file, name)
        || !in_file_scope(facts, target, file, in_scope)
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
}
