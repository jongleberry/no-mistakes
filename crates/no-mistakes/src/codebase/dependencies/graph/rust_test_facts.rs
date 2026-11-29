use super::{Edge, EdgeKind, NodeId, PathInterner};
use crate::codebase::ts_source::SourceStore;
use crate::fx::{fx_map, FxHashMap, PathSet};
use rayon::prelude::*;
use serde::Deserialize;
use std::path::{Path, PathBuf};

mod modules;
mod resolution;
mod syntax;
use modules::Modules;
use resolution::resolve_use;

#[derive(Default)]
pub(crate) struct RustTestFacts {
    crates: FxHashMap<PathBuf, String>,
    inline: FxHashMap<PathBuf, Vec<InlineTest>>,
    pub(crate) failed: PathSet,
}

pub(crate) struct InlineTest {
    pub(crate) name: String,
    pub(crate) line: usize,
    pub(crate) uses_parent: bool,
}

#[derive(Deserialize)]
struct Manifest {
    package: Option<Named>,
    lib: Option<Named>,
}

#[derive(Deserialize)]
struct Named {
    name: Option<String>,
}

impl RustTestFacts {
    pub(crate) fn owner<'a>(&self, path: &'a Path) -> Option<&'a Path> {
        path.ancestors()
            .find(|ancestor| self.crates.contains_key(*ancestor))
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
    for manifest in files.iter().filter(|path| path.ends_with("Cargo.toml")) {
        let Some(directory) = manifest.parent() else {
            continue;
        };
        if let Some(name) = crate_name(sources, manifest) {
            facts.crates.insert(directory.to_path_buf(), name);
        }
    }
    let parsed: Vec<_> = files
        .par_iter()
        .filter(|file| file.extension().is_some_and(|ext| ext == "rs"))
        .filter_map(|file| {
            let owner = facts.owner(file)?;
            let parsed = sources
                .read_path(file)
                .ok()
                .and_then(|source| syntax::parse(&source).ok());
            Some((file, owner, parsed))
        })
        .collect();
    let inventory: PathSet = parsed.iter().map(|(file, _, _)| (*file).clone()).collect();
    let modules = Modules::new(&parsed, &inventory);
    let mut crate_names = fx_map();
    for (path, name) in &facts.crates {
        crate_names
            .entry(name.as_str())
            .or_insert_with(Vec::new)
            .push(path.as_path());
    }
    let mut edges = Vec::new();
    for (file, owner, parsed) in &parsed {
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
                            resolve_use(path, file, owner, &modules, &crate_names).is_some_and(
                                |target| {
                                    target.file == file.as_path() && target.inline == test.parent
                                },
                            )
                        }),
                    })
                    .collect(),
            );
        }
        for path in &parsed.paths {
            if let Some(target) = resolve_use(path, file, owner, &modules, &crate_names) {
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

fn crate_name(sources: &SourceStore, path: &Path) -> Option<String> {
    let source = sources.read_path(path).ok()?;
    let manifest: Manifest = toml::from_str(&source).ok()?;
    let name = manifest
        .lib
        .and_then(|lib| lib.name)
        .or(manifest.package?.name)?;
    Some(name.replace('-', "_"))
}
