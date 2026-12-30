use super::{lineage::Kind, Reader, Stmt};
use no_mistakes_core::codebase::ts_source::SourceStore;
use rayon::prelude::*;
use std::{
    collections::{BTreeMap, VecDeque},
    path::{Path, PathBuf},
    sync::Arc,
};

mod scan;

#[derive(Default)]
pub(in super::super) struct Index {
    pub(super) errors: BTreeMap<PathBuf, String>,
    pub(super) bases: BTreeMap<PathBuf, Vec<String>>,
    pub(super) seeds: BTreeMap<(PathBuf, String), Kind>,
    pub(super) modules: BTreeMap<PathBuf, (Arc<str>, Arc<super::ModModule>)>,
    pub(super) exports: BTreeMap<String, String>,
    pub(super) definitions: BTreeMap<String, (PathBuf, String)>,
    pub(super) globals: BTreeMap<PathBuf, super::lineage::Bindings>,
    kinds: BTreeMap<String, Kind>,
    packages: BTreeMap<PathBuf, String>,
}

impl Index {
    pub(super) fn package(&self, path: &Path) -> &str {
        self.packages.get(path).map_or("", String::as_str)
    }

    pub(super) fn kind(&self, name: &str) -> Kind {
        self.kinds.get(name).copied().unwrap_or(Kind::Unknown)
    }

    pub(in super::super) fn new(
        root: &Path,
        files: &[PathBuf],
        sources: &SourceStore,
        extra: &[String],
    ) -> Self {
        let py_files: Vec<_> = files
            .iter()
            .filter(|p| p.extension().is_some_and(|e| e == "py"))
            .collect();
        if py_files.is_empty() {
            return Self::default();
        }
        let scanned: Vec<_> = py_files
            .par_iter()
            .map(|path| (*path, scan::scan_file(root, path, sources)))
            .collect();
        let mut index = Self::default();
        let mut parents = BTreeMap::new();
        for (path, result) in scanned {
            let file = match result {
                Ok(file) => file,
                Err(error) => {
                    index.errors.insert(path.clone(), error);
                    continue;
                }
            };
            index.packages.insert(file.path.clone(), file.package);
            index.definitions.extend(file.definitions);
            index.bases.insert(file.path.clone(), file.bases);
            parents.extend(file.parents);
            for (name, target) in &file.globals {
                let export = format!("{}.{name}", file.prefix);
                index.exports.insert(export.clone(), target.clone());
                parents.insert(export, vec![target.clone()]);
            }
            index.globals.insert(file.path.clone(), file.globals);
            index.modules.insert(file.path, (file.source, file.module));
        }
        for name in [
            "unittest.TestCase",
            "django.test.TestCase",
            "django.test.SimpleTestCase",
            "django.test.TransactionTestCase",
            "django.test.LiveServerTestCase",
            "rest_framework.test.APITestCase",
            "rest_framework.test.APISimpleTestCase",
            "rest_framework.test.APITransactionTestCase",
            "rest_framework.test.APILiveServerTestCase",
        ]
        .into_iter()
        .chain(extra.iter().map(String::as_str))
        {
            index.kinds.insert(name.to_owned(), Kind::Unit);
        }
        index
            .kinds
            .insert("unittest.IsolatedAsyncioTestCase".into(), Kind::Async);
        for (name, kind) in &index.kinds {
            if let Some(definition) = index.definition(name) {
                let key = definition.clone();
                index
                    .seeds
                    .entry(key)
                    .and_modify(|old| *old = (*old).max(*kind))
                    .or_insert(*kind);
            }
        }
        index.resolve(parents);
        index
    }

    pub(super) fn definition(&self, name: &str) -> Option<&(PathBuf, String)> {
        let mut name = name;
        let mut seen = std::collections::BTreeSet::new();
        while let Some(target) = self.exports.get(name) {
            if !seen.insert(name) {
                return None;
            }
            name = target;
        }
        self.definitions.get(name)
    }

    // Propagate only proven classifications. Cyclic imports with no known
    // ancestor stay unknown, and a mixin cannot erase a unittest base.
    fn resolve(&mut self, parents: BTreeMap<String, Vec<String>>) {
        let mut children: BTreeMap<&str, Vec<&String>> = BTreeMap::new();
        let mut queue = VecDeque::new();
        for (name, bases) in &parents {
            queue.push_back(name);
            for base in bases {
                children.entry(base).or_default().push(name);
            }
        }
        while let Some(name) = queue.pop_front() {
            let kind = parents[name]
                .iter()
                .fold(Kind::Plain, |kind, base| kind.max(self.kind(base)));
            if kind != Kind::Unknown && self.kinds.get(name).is_none_or(|old| *old < kind) {
                self.kinds.insert(name.clone(), kind);
                if let Some(dependents) = children.get(name.as_str()) {
                    queue.extend(dependents);
                }
            }
        }
    }
}
