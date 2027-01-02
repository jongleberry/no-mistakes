use super::resolve::{
    global_usings, owner_accessible, resolve_field_type, single_declaring_file, TypeCatalog,
};
use super::{Field, Index};
use crate::codebase::dependencies::graph::dotnet_file_scope;
use crate::codebase::dotnet::{DotnetFactMap, DotnetFileFacts, PartialField, PartialRead};
use crate::fx::FxHashMap;
use std::collections::BTreeSet;
use std::path::Path;

pub(super) struct ReadContext<'a> {
    pub facts: &'a DotnetFactMap,
    pub target: &'a DotnetFileFacts,
    pub fields: &'a FxHashMap<Field<'a>, Vec<(&'a DotnetFileFacts, &'a PartialField)>>,
    pub catalogs: FxHashMap<&'a Path, TypeCatalog>,
    pub globals: FxHashMap<&'a Path, Vec<&'a str>>,
}

impl<'a> ReadContext<'a> {
    pub(super) fn record_partial_read(
        &mut self,
        unit: &'a Path,
        file: &'a DotnetFileFacts,
        read: &PartialRead,
        in_scope: &mut Option<bool>,
        index: &mut Index,
    ) {
        let part_id = &file.visibility.parts[&read.owner_offset];
        let Some(matched) = self.fields.get(&(unit, part_id.as_str(), &read.receiver)) else {
            return;
        };
        let candidates: Vec<_> = matched
            .iter()
            .filter(|(_, field)| !read.in_static || field.is_static)
            .collect();
        if candidates.is_empty() || !in_file_scope(self.facts, self.target, file, in_scope) {
            return;
        }
        let catalog = self
            .catalogs
            .entry(unit)
            .or_insert_with(|| TypeCatalog::build(self.facts, unit));
        let unit_globals = self
            .globals
            .entry(unit)
            .or_insert_with(|| global_usings(self.facts, unit));
        let mut resolved_ids = BTreeSet::new();
        let mut uncertain = file.has_parse_error || self.target.has_parse_error;
        for (field_file, field) in &candidates {
            uncertain |= field.conditional || field_file.has_parse_error;
            resolved_ids.extend(resolve_field_type(
                catalog,
                unit_globals,
                field_file,
                part_id,
                field,
            ));
        }
        let Some(owners) = self.target.visibility.member_identities.get(&read.member) else {
            return;
        };
        let Some(matched_owner) = owners.iter().find(|owner| {
            resolved_ids.contains(&owner.identity)
                && owner_accessible(self.facts, self.target, file, owner)
        }) else {
            return;
        };
        let proven = !uncertain
            && resolved_ids.len() == 1
            && single_declaring_file(self.facts, unit, &matched_owner.identity, &read.member);
        let map = if proven {
            &mut index.proven
        } else {
            &mut index.callers
        };
        map.entry(read.member.clone())
            .or_default()
            .insert(file.path.clone());
    }
}

pub(super) fn in_file_scope(
    facts: &DotnetFactMap,
    target: &DotnetFileFacts,
    file: &DotnetFileFacts,
    cache: &mut Option<bool>,
) -> bool {
    *cache.get_or_insert_with(|| {
        let scope = dotnet_file_scope(facts, file);
        target.compilations(facts).any(|p| scope.contains(p))
    })
}

pub(super) fn visible_legacy(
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
