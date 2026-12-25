//! Names that a borrowed file imports from the package that compiles it, where
//! the code of that package does not lead to the declaration.
use super::super::super::syntax::{Parsed, ScopedPath};
use super::super::borrowed::By;
use super::super::names::Names;
use super::{Kind, Trace};
use rayon::prelude::*;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// A file, the folder of a package that compiles it, and those names.
pub(crate) type LostNames = (PathBuf, PathBuf, BTreeSet<String>);

pub(super) fn lost_names(names: &Names<'_>, by: &By) -> Vec<LostNames> {
    by.par_iter()
        .filter_map(|(file, packages)| {
            let (&file, &parsed) = names.parsed.get_key_value(file.as_path())?;
            Some((file, parsed, packages))
        })
        .flat_map_iter(|(file, parsed, packages)| {
            packages.iter().flatten().filter_map(move |package| {
                let lost = lost_in(names, file, parsed, package);
                (!lost.is_empty()).then(|| (file.to_owned(), package.clone(), lost))
            })
        })
        .collect()
}

fn lost_in(names: &Names<'_>, file: &Path, parsed: &Parsed, package: &Path) -> BTreeSet<String> {
    let tests = parsed.inline.iter().flat_map(|inline| &inline.paths);
    let mut lost = BTreeSet::new();
    for path in parsed.paths.iter().chain(tests) {
        let mounts = names.mounts.get(file).and_then(|at| at.get(&path.scope));
        let mounts = mounts.into_iter().flatten();
        let mounts = mounts.filter(|&&node| names.target_of(node).package == package);
        let found: Vec<_> = mounts.map(|&n| lost_on(names, n, file, path)).collect();
        // One place where the whole path leads on is enough.
        match found.iter().any(BTreeSet::is_empty) {
            true => {}
            false if found.is_empty() => lost.extend(names_inside(path)),
            false => lost.extend(found.into_iter().flatten()),
        }
    }
    lost
}

/// The names of the path that lead to no declaration. A path that leaves the
/// listed packages has none.
fn lost_on(names: &Names<'_>, node: usize, file: &Path, path: &ScopedPath) -> BTreeSet<String> {
    let mut trace = Trace::new(names);
    let found = trace.resolve(node, file, path, Kind::of(path));
    if found.is_some_and(|found| !found.is_empty()) || trace.lost.is_empty() {
        return BTreeSet::new();
    }
    // The name can also be lost on the way, behind a re-export.
    let imported = path.segments.last().filter(|_| path.import == Some(true));
    trace.lost.extend(imported.map(String::as_str));
    trace.lost.into_iter().map(str::to_string).collect()
}

/// The names of a path into the crate that compiles the file.
fn names_inside(path: &ScopedPath) -> impl Iterator<Item = String> + '_ {
    let keyword = |name: &&String| matches!(name.as_str(), "crate" | "super");
    let inside = !path.absolute && path.segments.first().is_some_and(|name| keyword(&name));
    let names = path.segments.iter().skip_while(keyword);
    names.filter(move |_| inside).cloned()
}
