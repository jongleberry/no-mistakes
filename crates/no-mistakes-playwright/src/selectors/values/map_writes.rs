use super::{Access, FileValues};
use crate::ast::{js_literal, module_export_name};
use crate::facts::static_exports::StaticExportValues;
use no_mistakes_ts_analysis::fetch::resolve::resolve_import_from_visible;
use no_mistakes_ts_facts::fx::{FxHashMap, FxHashSet, PathSet};
use no_mistakes_ts_facts::path_norm::normalize_path;
use oxc_ast::ast::{ImportDeclarationSpecifier, Statement};
use std::path::{Path, PathBuf};

type MemberWrites = Vec<(String, FxHashSet<String>)>;

#[derive(Default)]
pub(in super::super) struct MapWrites {
    pub(super) paths: FxHashMap<String, Option<PathBuf>>,
    names: FxHashMap<PathBuf, Vec<Option<String>>>,
    members: FxHashMap<PathBuf, MemberWrites>,
}

impl MapWrites {
    pub(super) fn affecting(&self, path: &Path, access: &Access) -> Vec<Option<String>> {
        let mut names = self.names.get(path).cloned().unwrap_or_default();
        for (name, keys) in self.members.get(path).into_iter().flatten() {
            if !matches!(access, Access::Member(key) | Access::Key(key) if !keys.contains(key)) {
                names.push(Some(name.clone()));
            }
        }
        names
    }
}

impl FileValues<'_> {
    /// The importing file sees writes and escapes, while only the exporter
    /// knows which of its public names share a declaration.
    pub(in super::super) fn track_map_writes(&self, visible: &PathSet) {
        self.map_writes
            .get_or_init(|| self.collect_map_writes(visible));
    }

    fn collect_map_writes(&self, visible: &PathSet) -> MapWrites {
        let mut changed = MapWrites::default();
        for statement in &self.program.body {
            let Statement::ImportDeclaration(import) = statement else {
                continue;
            };
            let Some(specifiers) = &import.specifiers else {
                continue;
            };
            let source = js_literal(&import.source);
            let Some(path) = changed.paths.entry(source.to_string()).or_insert_with(|| {
                resolve_import_from_visible(self.path, &source, visible)
                    .map(|path| normalize_path(&path))
            }) else {
                continue;
            };
            for specifier in specifiers {
                let (binding, name) = match specifier {
                    ImportDeclarationSpecifier::ImportSpecifier(item) => {
                        (&item.local, module_export_name(&item.imported))
                    }
                    ImportDeclarationSpecifier::ImportDefaultSpecifier(item) => {
                        (&item.local, "default".into())
                    }
                    ImportDeclarationSpecifier::ImportNamespaceSpecifier(item) => {
                        if let Some(symbol) = item.local.symbol_id.get() {
                            super::writes::namespace::collect(
                                self.semantic(),
                                symbol,
                                changed.names.entry(path.clone()).or_default(),
                            );
                        }
                        continue;
                    }
                };
                if let Some(symbol) = binding.symbol_id.get() {
                    let writes = self.writes(symbol);
                    if writes.member && !writes.escaped && !writes.unknown_key {
                        changed
                            .members
                            .entry(path.clone())
                            .or_default()
                            .push((name.into_owned(), writes.keys.clone()));
                    } else if writes.member || writes.escaped {
                        changed
                            .names
                            .entry(path.clone())
                            .or_default()
                            .push(Some(name.into_owned()));
                    }
                }
            }
        }
        changed
    }
}

pub(super) fn changed(file: &StaticExportValues, name: &str, writes: &[Option<String>]) -> bool {
    let binding = |name: &str| file.exports.get(name)?.map_binding.as_deref();
    binding(name).is_some_and(|id| {
        writes.iter().any(|other| {
            other
                .as_deref()
                .is_none_or(|name| binding(name) == Some(id))
        })
    })
}
