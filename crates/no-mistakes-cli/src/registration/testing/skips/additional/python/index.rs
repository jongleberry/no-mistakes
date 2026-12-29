use super::{lineage::Kind, Reader, Stmt};
use no_mistakes_core::codebase::{
    lang_frontends::source_text::read_frontend_source, ts_source::SourceStore,
};
use std::{
    collections::{BTreeMap, VecDeque},
    path::{Path, PathBuf},
};

#[derive(Default)]
pub(in super::super) struct Index {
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
        let mut index = Self::default();
        let mut parents = BTreeMap::new();
        for path in files
            .iter()
            .filter(|p| p.extension().is_some_and(|e| e == "py"))
        {
            let Ok(rel) = path.strip_prefix(root) else {
                continue;
            };
            let Ok(source) = read_frontend_source(path, sources) else {
                continue;
            };
            let Ok(module) = sources.python_module(path, &source) else {
                continue;
            };
            let module_path =
                no_mistakes_invocation::RepoPath::slash_os_display(&rel.with_extension(""));
            let package = module_path
                .rsplit_once('/')
                .map_or("", |(dir, _)| dir)
                .replace('/', ".");
            let prefix = if path.ends_with("__init__.py") {
                package.clone()
            } else {
                module_path.replace('/', ".")
            };
            index.packages.insert(path.clone(), package);
            let mut reader = Reader::new("", &index, path);
            // Capture the binding at definition time. Export only names still
            // bound at module exit, even if an earlier class had the same name.
            for stmt in &module.body {
                if let Stmt::ClassDef(class) = stmt {
                    let key = format!("{prefix}.{}", super::lineage::key(class));
                    let bases = class
                        .bases()
                        .iter()
                        .map(|base| {
                            if base.is_call_expr() {
                                String::new()
                            } else {
                                reader.name(base)
                            }
                        })
                        .collect::<Vec<_>>();
                    parents.insert(key.clone(), bases);
                    reader.imports.insert(class.name.to_string(), key);
                } else {
                    reader.bind_global(stmt);
                }
            }
            for (name, target) in reader.imports {
                parents.insert(format!("{prefix}.{name}"), vec![target]);
            }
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
        index.resolve(parents);
        index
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
            if kind != Kind::Unknown && self.kind(name) != kind {
                self.kinds.insert(name.clone(), kind);
                if let Some(dependents) = children.get(name.as_str()) {
                    queue.extend(dependents);
                }
            }
        }
    }
}
