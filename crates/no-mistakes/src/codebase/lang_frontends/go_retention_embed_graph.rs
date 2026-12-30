//! Resolve Go embedding and package-import relationships once for retention.
use super::super::super::facts::{LangFactMap, LangFileFacts, SubjectSymbols};
use super::super::retention_sort::is_test_go;
use super::super::{EmbedTarget, Types};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(super) type PkgKey<'a> = (Option<&'a Path>, &'a str);
pub(super) type TypeKey<'a> = (PkgKey<'a>, &'a str);

// Tests consume the production package. Imports of production code must
// never bring in that package's test-only interfaces or dependencies.
pub(super) type ImportKey<'a> = (Option<&'a Path>, bool);

#[derive(Default)]
pub(super) struct EmbedGraph<'a> {
    pub wrappers: BTreeMap<TypeKey<'a>, BTreeSet<TypeKey<'a>>>,
    pub files: BTreeMap<ImportKey<'a>, Vec<&'a LangFileFacts>>,
    pub imports: BTreeMap<ImportKey<'a>, BTreeSet<ImportKey<'a>>>,
    pub importers: BTreeMap<ImportKey<'a>, BTreeSet<ImportKey<'a>>>,
}

fn module_keys<'a>(facts: &'a LangFactMap, module: &str) -> BTreeSet<PkgKey<'a>> {
    facts
        .files_by_module
        .get(module)
        .into_iter()
        .flatten()
        .filter(|path| !is_test_go(path))
        .filter_map(|path| facts.files.get(path))
        .filter_map(|file| {
            let types = file.go_types.as_deref()?;
            Some((file.path.parent(), types.package.as_str()))
        })
        .collect()
}

impl<'a> EmbedGraph<'a> {
    fn connect(&mut self, source: ImportKey<'a>, target: ImportKey<'a>) {
        if target != source {
            self.importers.entry(target).or_default().insert(source);
            self.imports.entry(source).or_default().insert(target);
        }
    }

    fn record_file(&mut self, facts: &'a LangFactMap, file: &'a LangFileFacts) {
        let dir = file.path.parent();
        let test = is_test_go(&file.path);
        let source = (dir, test);
        self.files.entry(source).or_default().push(file);
        if test {
            self.connect(source, (dir, false));
        }
        let mut record = |import: &str| {
            for module in facts.go_modules(&file.path, import) {
                for path in facts.files_by_module.get(module).into_iter().flatten() {
                    if !is_test_go(path) {
                        self.connect(source, (path.parent(), false));
                    }
                }
            }
        };
        if let Some(names) = &file.go_names {
            for import in names.go_import_aliases.keys() {
                record(import);
            }
        } else {
            for import in &file.imports {
                record(import);
            }
        }
    }
}

fn qualified_packages<'a>(
    facts: &'a LangFactMap,
    file: &'a LangFileFacts,
    names: &SubjectSymbols,
    alias: &str,
) -> BTreeSet<PkgKey<'a>> {
    let mut packages = BTreeSet::new();
    for (import, aliases) in &names.go_import_aliases {
        let explicit = aliases.contains(&Some(alias.to_owned()));
        if !explicit && !aliases.contains(&None) {
            continue;
        }
        for module in facts.go_modules(&file.path, import) {
            for key in module_keys(facts, module) {
                if explicit || key.1 == alias {
                    packages.insert(key);
                }
            }
        }
    }
    packages
}

fn dot_packages<'a>(
    facts: &'a LangFactMap,
    file: &'a LangFileFacts,
    names: &SubjectSymbols,
) -> BTreeSet<PkgKey<'a>> {
    let mut packages = BTreeSet::new();
    for (import, aliases) in &names.go_import_aliases {
        if !aliases.contains(&Some(".".to_owned())) {
            continue;
        }
        for module in facts.go_modules(&file.path, import) {
            packages.extend(module_keys(facts, module));
        }
    }
    packages
}

fn record_embeds<'a>(
    facts: &'a LangFactMap,
    file: &'a LangFileFacts,
    names: &SubjectSymbols,
    source: PkgKey<'a>,
    types: &'a Types,
    graph: &mut EmbedGraph<'a>,
) {
    for (wrapper, target) in types.embeds.iter().chain(&types.underlying) {
        let wrapper = (source, wrapper.as_str());
        if let EmbedTarget::Local(ty) = target {
            graph
                .wrappers
                .entry((source, ty.as_str()))
                .or_default()
                .insert(wrapper);
            for package in dot_packages(facts, file, names) {
                graph
                    .wrappers
                    .entry((package, ty.as_str()))
                    .or_default()
                    .insert(wrapper);
            }
        } else if let EmbedTarget::Qualified(alias, ty) = target {
            for package in qualified_packages(facts, file, names, alias) {
                graph
                    .wrappers
                    .entry((package, ty.as_str()))
                    .or_default()
                    .insert(wrapper);
            }
        }
    }
}

pub(super) fn build_embed_graph(facts: &LangFactMap) -> EmbedGraph<'_> {
    let mut graph = EmbedGraph::default();
    for file in facts.files.values() {
        graph.record_file(facts, file);
        let (Some(types), Some(names)) = (file.go_types.as_deref(), file.go_names.as_deref())
        else {
            continue;
        };
        let source = (file.path.parent(), types.package.as_str());
        record_embeds(facts, file, names, source, types, &mut graph);
    }
    graph
}
