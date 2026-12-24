//! Files that one package compiles from another package's folder. Their folder
//! does not say which dependencies they see.
use super::super::syntax::{Borrowed, Module};
use super::super::{modules, OrdinaryWorkspace};
use super::ExternalPaths;
use crate::codebase::ts_resolver::normalize_path;
use crate::fx::{FxHashMap, FxHashSet, PathSet};
use std::path::{Path, PathBuf};

/// Whether an `include!` of any file counts outside the listed packages too.
const UNLISTED_ANY_INCLUDE_COUNTS: bool = true;

/// Those files and the modules below them: taken by a manifest target, by
/// `#[path]`, or by `include!`. `unlisted` holds the files outside the listed
/// packages that can name another file.
pub(crate) fn borrowed_files(
    workspace: &OrdinaryWorkspace,
    files: &[(PathBuf, ExternalPaths)],
    unlisted: &[(PathBuf, ExternalPaths)],
) -> PathSet {
    let all = || files.iter().chain(unlisted);
    let graph = Links {
        inventory: all().map(|(path, _)| path.clone()).collect(),
        declarations: all().map(|(path, links)| (path.as_path(), links)).collect(),
    };
    let targets = workspace.borrowed_targets.iter();
    let mut pending: Vec<_> = targets.map(|path| (path.clone(), true)).collect();
    let mut names = FxHashSet::default();
    let listed = files.iter().map(|file| (true, file));
    for (listed, (file, links)) in listed.chain(unlisted.iter().map(|file| (false, file))) {
        let package = workspace.package_dir(file);
        let mut found = graph.children(file, false);
        found.retain(|(child, _)| workspace.package_dir(child) != package);
        pending.extend(found);
        for include in links
            .parsed()
            .into_iter()
            .flat_map(|p| &p.borrowed_includes)
        {
            match include {
                Borrowed::Path(path) => {
                    let target = normalize_path(&file.parent().unwrap_or(file).join(path));
                    if workspace.package_dir(&target) != package {
                        pending.push((target, true));
                    }
                }
                Borrowed::Name(name) => {
                    names.insert(name.as_str());
                }
                Borrowed::Any if listed || UNLISTED_ANY_INCLUDE_COUNTS => return graph.inventory,
                Borrowed::Any => {}
            }
        }
    }
    let named = graph.inventory.iter().filter(|path| {
        let name = path.file_name().and_then(|name| name.to_str());
        name.is_some_and(|name| names.contains(name))
    });
    pending.extend(named.map(|path| (path.clone(), true)));
    let mut borrowed = PathSet::default();
    while let Some((file, directory_owned)) = pending.pop() {
        if borrowed.insert(file.clone()) {
            pending.extend(graph.children(&file, directory_owned));
        }
    }
    borrowed
}

struct Links<'a> {
    inventory: PathSet,
    declarations: FxHashMap<&'a Path, &'a ExternalPaths>,
}

impl Links<'_> {
    fn children(&self, file: &Path, directory_owned: bool) -> Vec<(PathBuf, bool)> {
        let Some(links) = self.declarations.get(file) else {
            return Vec::new();
        };
        let includes = links.includes.iter().map(|target| (target.clone(), true));
        let mut children: Vec<_> = includes.collect();
        for module in links.parsed().into_iter().flat_map(|p| &p.modules) {
            let conditional = module.conditional_paths.iter().map(|path| Module {
                path: Some(path.clone()),
                ..module.clone()
            });
            for declaration in std::iter::once(module.clone()).chain(conditional) {
                let child =
                    modules::declared_file(file, &declaration, &self.inventory, directory_owned);
                children.extend(child.map(|at| (at.to_owned(), declaration.path.is_some())));
            }
        }
        children
    }
}
