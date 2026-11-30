use super::{Edge, EdgeKind, NodeId, PathInterner};
use crate::codebase::ts_source::SourceStore;
use crate::fx::{fx_map, FxHashMap, PathSet};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

mod manifests;
mod modules;
mod owners;
use owners::find_owner;
mod resolution;
mod syntax;
use manifests::{Manifest, Package};
use modules::Modules;
use resolution::Resolver;

#[derive(Default)]
pub(crate) struct RustTestFacts {
    crates: FxHashMap<PathBuf, Package>,
    target_owners: FxHashMap<PathBuf, Option<PathBuf>>,
    explicit_tests: PathSet,
    test_helpers: PathSet,
    inline: FxHashMap<PathBuf, Vec<InlineTest>>,
    pub(crate) failed: PathSet,
}

pub(crate) struct InlineTest {
    pub(crate) name: String,
    pub(crate) line: usize,
    pub(crate) uses_parent: bool,
}

impl RustTestFacts {
    pub(crate) fn owner<'a>(&'a self, path: &'a Path) -> Option<&'a Path> {
        find_owner(path, &self.target_owners, &self.crates)
    }

    pub(crate) fn explicit_test(&self, path: &Path) -> bool {
        self.explicit_tests.contains(path)
    }

    pub(crate) fn explicit_test_helper(&self, path: &Path) -> bool {
        self.test_helpers.contains(path)
    }

    pub(crate) fn inline(&self, path: &Path) -> &[InlineTest] {
        self.inline.get(path).map(Vec::as_slice).unwrap_or_default()
    }
}

pub(super) fn collect(
    files: &[PathBuf],
    sources: &SourceStore,
    interner: &PathInterner,
) -> (RustTestFacts, Vec<Edge>) {
    let mut facts = RustTestFacts::default();
    let mut roots = PathSet::default();
    let manifests: FxHashMap<PathBuf, Manifest> = files
        .iter()
        .filter(|path| path.ends_with("Cargo.toml"))
        .filter_map(|path| {
            let source = sources.read_path(path).ok()?;
            Some((path.parent()?.to_path_buf(), toml::from_str(&source).ok()?))
        })
        .collect();
    let inherited_editions: FxHashMap<_, _> = manifests
        .iter()
        .filter_map(|(directory, manifest)| {
            let explicit = manifest.workspace_path(directory);
            let workspace = if let Some(path) = explicit {
                manifests.get(&path)
            } else {
                directory
                    .ancestors()
                    .filter_map(|path| manifests.get(path))
                    .find(|manifest| manifest.is_workspace())
            };
            Some((
                directory.clone(),
                workspace?.workspace_edition()?.to_owned(),
            ))
        })
        .collect();
    let rust_inventory: PathSet = files
        .iter()
        .filter(|file| file.extension().is_some_and(|ext| ext == "rs"))
        .cloned()
        .collect();
    for (directory, manifest) in manifests {
        manifest.record_explicit_targets(&directory, &mut facts.target_owners);
        let inherited = inherited_editions.get(&directory).map(String::as_str);
        if let Some(package) = manifest.package(
            &directory,
            inherited,
            &rust_inventory,
            &mut roots,
            &mut facts.explicit_tests,
        ) {
            facts.crates.insert(directory, package);
        }
    }
    let parsed: Vec<_> = files
        .par_iter()
        .filter(|file| file.extension().is_some_and(|ext| ext == "rs"))
        .filter_map(|file| {
            let owner = find_owner(file, &facts.target_owners, &facts.crates)?;
            let parsed = sources
                .read_path(file)
                .ok()
                .and_then(|source| syntax::parse(&source).ok());
            Some((file, owner, parsed))
        })
        .collect();
    let inventory: PathSet = parsed.iter().map(|(file, _, _)| (*file).clone()).collect();
    roots.extend(
        parsed
            .iter()
            .filter(|(file, owner, _)| {
                facts
                    .crates
                    .get(*owner)
                    .is_some_and(|package| package.inferred_root(file, owner))
            })
            .map(|(file, _, _)| (*file).clone()),
    );
    let modules = Modules::new(&parsed, &inventory, &roots);
    if !facts.explicit_tests.is_empty() {
        facts.test_helpers.extend(
            parsed
                .iter()
                .filter(|(file, _, _)| {
                    !roots.contains(file.as_path())
                        && modules.only_test_roots(file, &facts.explicit_tests)
                })
                .map(|(file, _, _)| (*file).clone()),
        );
    }
    let mut crate_names = fx_map();
    for package in facts.crates.values() {
        if let Some(library) = &package.library {
            crate_names
                .entry(package.library_name.as_str())
                .or_insert_with(Vec::new)
                .push(library.as_path());
        }
    }
    let mut edges = Vec::new();
    let resolver = Resolver {
        modules: &modules,
        packages: &facts.crates,
        crate_names: &crate_names,
    };
    for (file, _, parsed) in &parsed {
        let Some(parsed) = parsed else {
            facts.failed.insert((*file).clone());
            continue;
        };
        if !parsed.inline.is_empty() {
            facts.inline.insert(
                (*file).clone(),
                parsed
                    .inline
                    .iter()
                    .map(|test| InlineTest {
                        name: test.name.clone(),
                        line: test.line,
                        uses_parent: test.paths.iter().any(|path| {
                            resolver.resolve(path, file).is_some_and(|target| {
                                target.file == file.as_path() && target.inline == test.parent
                            })
                        }),
                    })
                    .collect(),
            );
        }
        for path in parsed
            .paths
            .iter()
            .chain(parsed.inline.iter().flat_map(|test| &test.paths))
        {
            if let Some(target) = resolver.resolve(path, file) {
                if file.as_path() != target.file {
                    edges.push((
                        NodeId::file_in(interner, file),
                        NodeId::file_in(interner, target.file),
                        EdgeKind::RustUse,
                    ));
                }
            }
        }
    }
    for (parent, child) in modules.attachments() {
        edges.push((
            NodeId::file_in(interner, parent),
            NodeId::file_in(interner, child),
            EdgeKind::RustMod,
        ));
    }
    (facts, edges)
}
