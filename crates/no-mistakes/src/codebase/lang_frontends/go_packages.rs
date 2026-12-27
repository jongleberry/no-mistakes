//! Links between the files of one Go package, which need no import to use each
//! other.

use super::facts::{LangFactMap, LangFileFacts, SubjectSymbols};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(crate) enum PackageLink {
    /// A test file and a file that `go test` compiles into the same run.
    Tested,
    /// A use of a package-level name and a file that declares it.
    Used,
}

/// A name declared in several files has one declaration per build variant. All
/// of them count, as every variant contributes to the graph by default.
pub(crate) fn links<'a>(
    facts: &'a LangFactMap,
    mut emit: impl FnMut(&'a Path, &'a Path, PackageLink),
) {
    let mut sources: BTreeMap<_, Vec<&Path>> = BTreeMap::new();
    let mut declared: BTreeMap<_, Vec<&Path>> = BTreeMap::new();
    for (path, names) in named_files(facts) {
        let package = (path.parent(), names.namespace.as_str());
        if !is_test(path) {
            sources.entry(package).or_default().push(path);
        }
        for name in &names.declarations {
            let name = name.as_str();
            declared.entry((package, name)).or_default().push(path);
        }
    }
    for (path, names) in named_files(facts) {
        let namespace = names.namespace.as_str();
        if is_test(path) {
            // `package cart_test` sits beside `package cart` and tests it.
            let external = namespace.strip_suffix("_test");
            let packages = std::iter::once(namespace).chain(external);
            for target in packages
                .filter_map(|name| sources.get(&(path.parent(), name)))
                .flatten()
            {
                emit(path, target, PackageLink::Tested);
            }
        }
        // One build cannot declare a name twice, so a file that declares a name
        // uses its own. The other declarations belong to other builds.
        let used: BTreeSet<_> = names
            .references
            .difference(&names.declarations)
            .filter_map(|name| declared.get(&((path.parent(), namespace), name.as_str())))
            .flatten()
            .collect();
        for target in used {
            if visible_from(path, target) {
                emit(path, target, PackageLink::Used);
            }
        }
    }
}

fn named_files(facts: &LangFactMap) -> impl Iterator<Item = (&Path, &SubjectSymbols)> {
    let files = facts.files.values();
    files.filter_map(|file: &LangFileFacts| Some((file.path.as_path(), file.go_names.as_deref()?)))
}

/// The files of every `package main`, with the tests `go test` runs beside it.
pub(crate) fn main_package(facts: &LangFactMap) -> impl Iterator<Item = &Path> {
    named_files(facts)
        .filter(|(path, names)| {
            names.namespace == "main" || (names.namespace == "main_test" && is_test(path))
        })
        .map(|(path, _)| path)
}

fn is_test(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.ends_with("_test.go"))
}

/// Only tests in this directory can compile against its test declarations.
pub(crate) fn visible_from(source: &Path, target: &Path) -> bool {
    !is_test(target) || (is_test(source) && source.parent() == target.parent())
}
