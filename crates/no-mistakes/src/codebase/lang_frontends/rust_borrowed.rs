//! Records which other packages compile a file, so that its names are judged by
//! what those packages can use too.
use crate::codebase::dependencies::graph::rust_test_facts::{borrowed_files, Borrowed};
use crate::codebase::dependencies::graph::rust_test_facts::{ExternalPaths, OrdinaryWorkspace};
use crate::codebase::lang_frontends::facts::LangFactMap;
use crate::codebase::ts_source::SourceStore;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[path = "rust_unlisted.rs"]
mod unlisted;

/// Returns the links of the files outside the listed packages.
pub(super) fn record_borrowed(
    root: &Path,
    workspace: &OrdinaryWorkspace,
    (all_files, listed): (&[PathBuf], &[(PathBuf, ExternalPaths)]),
    facts: &mut LangFactMap,
    sources: &SourceStore,
) -> Vec<(PathBuf, ExternalPaths)> {
    let unlisted = unlisted::unlisted_links(all_files, listed, sources);
    let rust = |path: &&PathBuf| path.extension().is_some_and(|extension| extension == "rs");
    let inventory = all_files.iter().filter(rust).cloned().collect();
    let borrowed = borrowed_files(workspace, listed, &unlisted, inventory);
    record(root, workspace, borrowed, facts);
    unlisted
}

fn record(root: &Path, workspace: &OrdinaryWorkspace, borrowed: Borrowed, facts: &mut LangFactMap) {
    let mut unlisted = BTreeSet::new();
    let borrowers = borrowed.by.values().flatten().flatten();
    let unread = borrowed
        .unread
        .iter()
        .filter_map(|one| one.package.as_ref());
    for dir in borrowers.chain(unread) {
        if !workspace.packages.contains_key(dir) {
            unlisted.insert(dir);
        }
    }
    let unlisted: Vec<&PathBuf> = unlisted.into_iter().collect();
    let closures = workspace.closures.as_ref();
    let closures = closures.filter(|_| !unlisted.is_empty());
    let reachable = closures.map(|closures| closures.of(&unlisted));
    for (dir, reachable) in reachable.into_iter().flatten() {
        let packages = reachable
            .iter()
            .filter_map(|dir| workspace.packages.get(dir));
        let names = packages.map(|package| package.name.clone()).collect();
        facts
            .crate_reach
            .insert(workspace.name_of(root, &dir), names);
    }
    for (file, packages) in borrowed.by {
        if packages.contains(&None) {
            facts.unbound_files.insert(file.clone());
        }
        let packages = packages.iter().flatten();
        let named = packages.map(|dir| (workspace.name_of(root, dir), dir.clone()));
        facts.compiled_by.insert(file, named.collect());
    }
    facts.unread_includes = borrowed.unread;
    for include in &mut facts.unread_includes {
        let package = include.package.as_deref();
        include.package_name = package.map(|dir| workspace.name_of(root, dir));
    }
}
