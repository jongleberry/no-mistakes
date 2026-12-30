//! Resolve Go embedding and package-import relationships once for retention.
use super::super::super::facts::{LangFactMap, LangFileFacts};
use super::super::{EmbedTarget, Types};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(super) type PkgKey<'a> = (Option<&'a Path>, &'a str);
pub(super) type TypeKey<'a> = (PkgKey<'a>, &'a str);

#[derive(Default)]
pub(super) struct EmbedGraph<'a> {
    pub wrappers: BTreeMap<TypeKey<'a>, BTreeSet<TypeKey<'a>>>,
    pub imports: BTreeMap<PkgKey<'a>, BTreeSet<PkgKey<'a>>>,
    pub type_users: BTreeMap<TypeKey<'a>, BTreeSet<PkgKey<'a>>>,
}

fn production_types(file: &LangFileFacts) -> Option<&Types> {
    if file
        .path
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.ends_with("_test.go"))
    {
        return None;
    }
    file.go_types.as_deref()
}

fn module_key<'a>(facts: &'a LangFactMap, module: &str) -> Option<PkgKey<'a>> {
    let path = facts.files_by_module.get(module)?.iter().next()?;
    let types = facts.files.get(path)?.go_types.as_deref()?;
    Some((path.parent(), types.package.as_str()))
}

fn record_import<'a>(
    facts: &'a LangFactMap,
    file: &'a LangFileFacts,
    source: PkgKey<'a>,
    import: &str,
    graph: &mut EmbedGraph<'a>,
) {
    for module in facts.go_modules(&file.path, import) {
        let Some(target) = module_key(facts, module) else {
            continue;
        };
        if target == source {
            continue;
        }
        graph.imports.entry(source).or_default().insert(target);
    }
}

fn qualified_packages<'a>(
    facts: &'a LangFactMap,
    file: &'a LangFileFacts,
    alias: &str,
) -> BTreeSet<PkgKey<'a>> {
    let mut packages = BTreeSet::new();
    let Some(names) = file.go_names.as_deref() else {
        return packages;
    };
    for (import, aliases) in &names.go_import_aliases {
        let explicit = aliases.contains(&Some(alias.to_owned()));
        if !explicit && !aliases.contains(&None) {
            continue;
        }
        for module in facts.go_modules(&file.path, import) {
            let Some(key) = module_key(facts, module) else {
                continue;
            };
            if explicit || key.1 == alias {
                packages.insert(key);
            }
        }
    }
    packages
}

fn dot_packages<'a>(facts: &'a LangFactMap, file: &'a LangFileFacts) -> BTreeSet<PkgKey<'a>> {
    let mut packages = BTreeSet::new();
    let Some(names) = file.go_names.as_deref() else {
        return packages;
    };
    for (import, aliases) in &names.go_import_aliases {
        if !aliases.contains(&Some(".".to_owned())) {
            continue;
        }
        for module in facts.go_modules(&file.path, import) {
            if let Some(key) = module_key(facts, module) {
                packages.insert(key);
            }
        }
    }
    packages
}

fn record_embeds<'a>(
    facts: &'a LangFactMap,
    file: &'a LangFileFacts,
    source: PkgKey<'a>,
    types: &'a Types,
    graph: &mut EmbedGraph<'a>,
) {
    for (wrapper, target) in &types.embeds {
        let wrapper = (source, wrapper.as_str());
        match target {
            EmbedTarget::Local(ty) => {
                graph
                    .wrappers
                    .entry((source, ty.as_str()))
                    .or_default()
                    .insert(wrapper);
                for package in dot_packages(facts, file) {
                    graph
                        .wrappers
                        .entry((package, ty.as_str()))
                        .or_default()
                        .insert(wrapper);
                }
            }
            EmbedTarget::Qualified(alias, ty) => {
                for package in qualified_packages(facts, file, alias) {
                    graph
                        .wrappers
                        .entry((package, ty.as_str()))
                        .or_default()
                        .insert(wrapper);
                }
            }
            EmbedTarget::Opaque => {}
        }
    }
}

fn record_type_uses<'a>(
    facts: &'a LangFactMap,
    file: &'a LangFileFacts,
    source: PkgKey<'a>,
    wanted: &BTreeSet<TypeKey<'a>>,
    graph: &mut EmbedGraph<'a>,
) {
    let Some(names) = file.go_names.as_deref() else {
        return;
    };
    for (alias, selected) in &names.go_selectors {
        for package in qualified_packages(facts, file, alias) {
            for name in selected {
                let key = (package, name.as_str());
                if wanted.contains(&key) {
                    graph.type_users.entry(key).or_default().insert(source);
                }
            }
        }
    }
    let dot = dot_packages(facts, file);
    for name in &names.references {
        let local = (source, name.as_str());
        if wanted.contains(&local) {
            graph.type_users.entry(local).or_default().insert(source);
        }
        for package in &dot {
            let key = (*package, name.as_str());
            if wanted.contains(&key) {
                graph.type_users.entry(key).or_default().insert(source);
            }
        }
    }
}

pub(super) fn build_embed_graph(facts: &LangFactMap) -> EmbedGraph<'_> {
    let mut graph = EmbedGraph::default();
    for file in facts.files.values() {
        let Some(types) = production_types(file) else {
            continue;
        };
        let source = (file.path.parent(), types.package.as_str());
        if let Some(names) = file.go_names.as_deref() {
            for import in names.go_import_aliases.keys() {
                record_import(facts, file, source, import, &mut graph);
            }
        }
        record_embeds(facts, file, source, types, &mut graph);
    }
    let wanted: BTreeSet<_> = graph.wrappers.values().flatten().copied().collect();
    for file in facts.files.values() {
        let Some(types) = production_types(file) else {
            continue;
        };
        let source = (file.path.parent(), types.package.as_str());
        record_type_uses(facts, file, source, &wanted, &mut graph);
    }
    graph
}
