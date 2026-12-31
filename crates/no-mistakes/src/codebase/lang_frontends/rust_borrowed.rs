//! Records which other packages compile a file, so that its names are judged by
//! what those packages can use too.
use crate::codebase::dependencies::graph::declared_lost_names;
use crate::codebase::dependencies::graph::rust_test_facts::{borrowed_files, Borrowed, LostNames};
use crate::codebase::dependencies::graph::rust_test_facts::{
    ordinary_workspace, ExternalPaths, OrdinaryWorkspace, UnreadInclude,
};
use crate::codebase::lang_frontends::facts::{configured_roots, files_under, LangFactMap};
use crate::codebase::ts_source::SourceStore;
use rayon::{iter::Either, prelude::*};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[path = "rust_unlisted.rs"]
mod unlisted;

/// Which package compiles which file, without the names in the files. A Cargo plan
/// needs no more than that.
#[doc(hidden)]
pub fn collect_compiled_files(
    root: &Path,
    all_files: &[PathBuf],
    packages: &[String],
    sources: &SourceStore,
) -> LangFactMap {
    let roots = configured_roots(root, packages);
    let workspace = ordinary_workspace(root, all_files, &roots, packages, sources);
    let files = files_under(all_files, &roots, "rs");
    let (listed, unread_files): (Vec<_>, Vec<_>) = files
        .into_par_iter()
        .filter(|path| !workspace.is_excluded_file(path))
        .partition_map(|path| {
            let source = match sources.read_path(&path) {
                Ok(source) => source,
                Err(error) => return Either::Right((path, error)),
            };
            sources.record_rust_parse();
            let package = workspace.owner_dir(&path);
            let links = unlisted::links(&path, &source, package, sources);
            Either::Left((path, links))
        });
    let mut facts = LangFactMap {
        unread_files: super::workspace_edges::unread_paths(&workspace, &unread_files, sources),
        ..Default::default()
    };
    let (borrowed, unlisted) = find_borrowed(&workspace, all_files, &listed, sources);
    record_borrowed(root, &workspace, (borrowed, Vec::new()), &mut facts);
    for (path, links) in listed.into_iter().chain(unlisted) {
        sources.save_rust_projection(&path, links.into_projection());
    }
    record_unreadable(&workspace, &unread_files, &mut facts);
    facts
}

/// What a file that cannot be read compiles is not known. Call this after
/// `record_borrowed`.
pub(super) fn record_unreadable(
    workspace: &OrdinaryWorkspace,
    unread_files: &[(PathBuf, Arc<std::io::Error>)],
    facts: &mut LangFactMap,
) {
    let unread = unread_files.iter().filter_map(|(file, error)| {
        let package = workspace.owner_dir(file)?;
        Some(UnreadInclude::whole_file(file, package, error))
    });
    facts.unread_includes.extend(unread);
}

/// Also returns the links of the files outside the listed packages.
pub(super) fn find_borrowed(
    workspace: &OrdinaryWorkspace,
    all_files: &[PathBuf],
    listed: &[(PathBuf, ExternalPaths)],
    sources: &SourceStore,
) -> (Borrowed, Vec<(PathBuf, ExternalPaths)>) {
    if listed.is_empty() {
        return Default::default();
    }
    let unlisted = unlisted::unlisted_links(all_files, listed, sources);
    let rust = |path: &&PathBuf| path.extension().is_some_and(|extension| extension == "rs");
    let inventory = all_files.iter().filter(rust).cloned().collect();
    let borrowed = borrowed_files(workspace, listed, &unlisted, inventory);
    (borrowed, unlisted)
}

pub(super) fn record_borrowed(
    root: &Path,
    workspace: &OrdinaryWorkspace,
    (borrowed, lost): (Borrowed, Vec<LostNames>),
    facts: &mut LangFactMap,
) {
    facts.rust_exclusions.clone_from(&workspace.excluded_dirs);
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
        let package = include.package.as_deref().filter(|_| !include.elsewhere);
        include.package_name = package.map(|dir| workspace.name_of(root, dir));
        let name = include.package_name.as_ref();
        let reach = name.and_then(|name| facts.crate_reach.get(name));
        // An unlisted package that uses no listed one has no names to link to.
        let linked = package.is_some_and(|dir| workspace.packages.contains_key(dir))
            || reach.is_none_or(|reach| !reach.is_empty());
        include.hides_links = linked && facts.files.keys().any(|file| include.can_take(file));
    }
    for (file, dir, names) in lost {
        let package = (dir.clone(), workspace.name_of(root, &dir));
        let mut lost = UnreadInclude::lost_names(file, package, names);
        lost.names = declared_lost_names(facts, &lost);
        if !lost.names.is_empty() {
            facts.unread_includes.push(lost);
        }
    }
}
