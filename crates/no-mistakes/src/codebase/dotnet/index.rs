use super::types::{DotnetFactMap, DotnetFileFacts};
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;

pub(super) fn index_file(facts: &mut DotnetFactMap, mut file: DotnetFileFacts) {
    if let Some(project) = &file.project {
        facts
            .files_by_project
            .entry(project.clone())
            .or_default()
            .insert(file.path.clone());
    }
    for namespace in &file.namespaces {
        facts
            .files_by_namespace
            .entry(namespace.clone())
            .or_default()
            .insert(file.path.clone());
    }
    let kinds = &file.declaration_kinds;
    for (index, declaration) in file.declarations.iter().enumerate() {
        let kind = kinds.get(index).copied().unwrap_or("declaration");
        let is_type = kinds.is_empty() || super::csharp_declarations::is_type_kind(kind);
        let private = if is_type {
            &file.visibility.types
        } else {
            &file.visibility.members
        };
        if private.contains_key(declaration) {
            continue;
        }
        insert_decl(&mut facts.symbol_declarations, &file, declaration);
        if is_type {
            insert_decl(&mut facts.declarations, &file, declaration);
        }
    }
    file.type_identities = file
        .type_declarations
        .iter()
        .map(|declaration| (declaration.start, declaration.identity.clone()))
        .collect();
    if !file.type_declarations.is_empty() {
        for (index, part) in file.visibility.contracts.iter().enumerate() {
            facts
                .type_parts
                .entry(part.identity.clone())
                .or_default()
                .push((file.path.clone(), index));
        }
    }
    for declaration in std::mem::take(&mut file.type_declarations) {
        facts
            .type_declarations
            .entry(declaration.name.clone())
            .or_default()
            .push((file.path.clone(), declaration));
    }
    for member_type in std::mem::take(&mut file.member_types) {
        let type_name = member_type.type_name;
        facts
            .member_types
            .entry(member_type.owner)
            .or_default()
            .entry(member_type.name)
            .or_default()
            .push((file.path.clone(), type_name));
    }
    for (_, member) in &file.member_refs {
        facts
            .member_refs_by_member
            .entry(member.clone())
            .or_default()
            .insert(file.path.clone());
    }
    for receiver_ref in &file.receiver_refs {
        facts
            .receiver_refs_by_member
            .entry(receiver_ref.member.clone())
            .or_default()
            .insert(file.path.clone());
    }
    for method in &file.methods {
        facts
            .methods
            .entry(method.clone())
            .or_default()
            .insert(file.path.clone());
    }
    facts.files.insert(file.path.clone(), file);
}

fn insert_decl(
    map: &mut HashMap<String, BTreeSet<PathBuf>>,
    file: &DotnetFileFacts,
    declaration: &str,
) {
    map.entry(declaration.to_string())
        .or_default()
        .insert(file.path.clone());
    for namespace in &file.namespaces {
        map.entry(format!("{namespace}.{declaration}"))
            .or_default()
            .insert(file.path.clone());
    }
}

impl DotnetFactMap {
    // Private names never enter the global type index. A signature query can
    // still see references in a sibling part of the same compilation. Project
    // references alone cannot join two declarations into a partial type.
    pub(crate) fn private_callers(
        &self,
        declaration: &std::path::Path,
        name: &str,
    ) -> Option<BTreeSet<PathBuf>> {
        // A visible namesake in either category needs ordinary global lookup.
        if self
            .symbol_declarations
            .get(name)
            .is_some_and(|paths| paths.contains(declaration))
        {
            return None;
        }
        let source = self.files.get(declaration)?;
        let types = source.visibility.types.get(name);
        let parts = types.or_else(|| source.visibility.members.get(name))?;
        let mut callers = BTreeSet::new();
        if parts.is_empty() {
            return Some(callers);
        }
        let receiver_targets = if types.is_none() {
            source.member_owners.get(name).map(|owners| {
                super::receiver_resolution::member_targets(self, declaration, name, owners)
            })
        } else {
            None
        };
        for file in self.files.values() {
            if file.path == declaration
                || !parts.iter().any(|offset| {
                    let part = &source.visibility.parts[offset];
                    file.visibility
                        .parts
                        .values()
                        .any(|candidate| candidate == part)
                })
            {
                continue;
            }
            let used = if types.is_some() {
                file.references.iter().any(|item| item == name)
            } else {
                receiver_targets.as_ref().is_some_and(|targets| {
                    file.member_refs.iter().any(|(receiver, member)| {
                        member == name
                            && super::receiver_resolution::match_type_name_with_targets(
                                self, targets, receiver, file,
                            ) == super::receiver_resolution::ReceiverMatch::Definite
                    }) || file.receiver_refs.iter().any(|receiver_ref| {
                        receiver_ref.member == name
                            && super::receiver_resolution::match_receiver_with_targets(
                                self,
                                targets,
                                &receiver_ref.receiver,
                                file,
                            ) == super::receiver_resolution::ReceiverMatch::Definite
                    })
                })
            };
            if used
                && self
                    .files_by_project
                    .values()
                    .any(|files| files.contains(declaration) && files.contains(&file.path))
            {
                callers.insert(file.path.clone());
            }
        }
        Some(callers)
    }
}
