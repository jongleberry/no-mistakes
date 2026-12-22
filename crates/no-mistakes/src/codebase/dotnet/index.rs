use super::types::{DotnetFactMap, DotnetFileFacts};
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;

pub(super) fn index_file(facts: &mut DotnetFactMap, file: DotnetFileFacts) {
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
        insert_decl(&mut facts.symbol_declarations, &file, declaration);
        if kinds.is_empty()
            || matches!(kind, "class" | "struct" | "interface" | "enum" | "delegate")
        {
            insert_decl(&mut facts.declarations, &file, declaration);
        }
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
