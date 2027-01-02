use crate::codebase::dependencies::graph::dotnet_project_scope;
use crate::codebase::dotnet::{DotnetFactMap, DotnetFileFacts, MemberOwner, PartialField};
use crate::fx::FxHashMap;
use std::collections::BTreeSet;
use std::path::Path;

#[derive(Default)]
pub(super) struct TypeCatalog {
    by_exact: FxHashMap<String, BTreeSet<String>>,
    by_stripped: FxHashMap<String, BTreeSet<String>>,
}

impl TypeCatalog {
    pub(super) fn build(facts: &DotnetFactMap, unit: &Path) -> Self {
        let mut catalog = Self::default();
        for project in dotnet_project_scope(facts, unit) {
            if let Some(paths) = facts.files_by_project.get(&project) {
                for path in paths {
                    if let Some(file) = facts.files.get(path) {
                        for part in &file.visibility.contracts {
                            catalog
                                .by_exact
                                .entry(part.identity.clone())
                                .or_default()
                                .insert(part.identity.clone());
                            catalog
                                .by_stripped
                                .entry(strip_prefix_zero(&part.identity))
                                .or_default()
                                .insert(part.identity.clone());
                        }
                    }
                }
            }
        }
        catalog
    }

    pub(super) fn lookup(&self, key: &str) -> Option<&BTreeSet<String>> {
        self.by_exact.get(key).or_else(|| self.by_stripped.get(key))
    }
}

pub(super) fn global_usings<'a>(facts: &'a DotnetFactMap, unit: &Path) -> Vec<&'a str> {
    let mut out = Vec::new();
    if let Some(project) = facts.projects.get(unit) {
        out.extend(project.usings.iter().map(String::as_str));
    }
    if let Some(paths) = facts.files_by_project.get(unit) {
        for path in paths {
            if let Some(file) = facts.files.get(path) {
                out.extend(file.global_usings.iter().map(String::as_str));
                for (ns, is_global) in &file.exports.usings {
                    if *is_global {
                        out.push(ns.as_str());
                    }
                }
            }
        }
    }
    out
}

pub(super) fn resolve_field_type(
    catalog: &TypeCatalog,
    globals: &[&str],
    field_file: &DotnetFileFacts,
    part_id: &str,
    field: &PartialField,
) -> BTreeSet<String> {
    let type_id = expand_alias(&field.type_id, field_file);
    if field.global_qualified {
        return catalog.lookup(&type_id).cloned().unwrap_or_default();
    }
    let mut scope = Some(part_id);
    while let Some(prefix) = scope {
        for candidate in [
            format!("{prefix}.{type_id}"),
            format!("{}.{type_id}", strip_all_zero(prefix)),
        ] {
            if let Some(found) = catalog.lookup(&candidate) {
                return found.clone();
            }
        }
        scope = prefix.rsplit_once('.').map(|(parent, _)| parent);
    }
    if let Some(found) = catalog.lookup(&type_id) {
        return found.clone();
    }
    let mut matches = BTreeSet::new();
    for ns in field_file
        .exports
        .usings
        .iter()
        .map(|(ns, _)| ns.as_str())
        .chain(field_file.usings.iter().map(String::as_str))
        .chain(globals.iter().copied())
    {
        if let Some(found) = catalog.lookup(&format!("{ns}.{type_id}")) {
            matches.extend(found.iter().cloned());
        }
    }
    matches
}

pub(super) fn owner_accessible(
    facts: &DotnetFactMap,
    target: &DotnetFileFacts,
    caller: &DotnetFileFacts,
    owner: &MemberOwner,
) -> bool {
    if let Some(part) = &owner.private_part {
        return caller
            .compilations(facts)
            .any(|unit| target.compilations(facts).any(|p| p == unit))
            && caller
                .visibility
                .parts
                .values()
                .any(|candidate| candidate == part);
    }
    if owner.internal_only {
        return caller.compilations(facts).any(|c_unit| {
            target.compilations(facts).any(|t_unit| {
                c_unit == t_unit
                    || facts.projects.get(t_unit).is_some_and(|tp| {
                        facts
                            .projects
                            .get(c_unit)
                            .is_some_and(|cp| tp.internals_visible_to.contains(&cp.assembly_name))
                    })
            })
        });
    }
    true
}

pub(super) fn single_declaring_file(
    facts: &DotnetFactMap,
    unit: &Path,
    type_id: &str,
    member: &str,
) -> bool {
    let mut count = 0usize;
    for project in dotnet_project_scope(facts, unit) {
        if let Some(paths) = facts.files_by_project.get(&project) {
            for path in paths {
                if let Some(file) = facts.files.get(path) {
                    if file
                        .visibility
                        .member_identities
                        .get(member)
                        .is_some_and(|owners| owners.iter().any(|o| o.identity == type_id))
                    {
                        count += 1;
                        if count > 1 {
                            return false;
                        }
                    }
                }
            }
        }
    }
    count == 1
}

fn expand_alias(type_id: &str, file: &DotnetFileFacts) -> String {
    let (head, rest) = match type_id.split_once('.') {
        Some((h, r)) => (h, Some(r)),
        None => (type_id, None),
    };
    let (stem, arity) = match head.rsplit_once('`') {
        Some((s, a)) => (s, Some(a)),
        None => (head, None),
    };
    if let Some((_, target, _)) = file.exports.aliases.iter().find(|(a, _, _)| a == stem) {
        return match (rest, arity) {
            (Some(r), _) => format!("{target}.{r}"),
            (None, Some(a)) => format!("{target}`{a}"),
            (None, None) => target.clone(),
        };
    }
    type_id.to_owned()
}

fn strip_prefix_zero(identity: &str) -> String {
    let Some((prefix, last)) = identity.rsplit_once('.') else {
        return identity.to_owned();
    };
    format!("{}.{last}", strip_all_zero(prefix))
}

fn strip_all_zero(prefix: &str) -> String {
    prefix
        .split('.')
        .map(|seg| seg.strip_suffix("`0").unwrap_or(seg))
        .collect::<Vec<_>>()
        .join(".")
}
