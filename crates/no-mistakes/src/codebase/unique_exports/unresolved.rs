use super::SourceFile;
use crate::codebase::ts_resolver::{is_bare_node_builtin, ImportResolverFacade};
use crate::codebase::ts_source::TS_JS_EXTENSIONS;
use crate::codebase::workspace_resolution::{
    package_name_and_subpath, IndexedWorkspaceMap, WorkspaceLoadKind,
};
use crate::fx::FxHashMap;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Characters that only mark an alias, as in `@posts`, `~posts` or `#posts`.
const ALIAS_MARKS: &[char] = &['@', '~', '#', '$', '^'];

/// The checked files by the last segment that a specifier of them has: `posts`
/// for `src/posts.js` and for `src/posts/index.js`.
pub(super) struct ModuleTails<'f> {
    by_name: FxHashMap<&'f str, Vec<ModuleTail<'f>>>,
}

struct ModuleTail<'f> {
    file: &'f Path,
    /// The segments before the last one, from the end.
    parents: Vec<&'f str>,
}

impl<'f> ModuleTails<'f> {
    pub(super) fn new(files: &'f HashMap<PathBuf, SourceFile>) -> Self {
        let mut by_name: FxHashMap<&str, Vec<ModuleTail<'_>>> = FxHashMap::default();
        for (file, source) in files {
            // Not the absolute path: a checkout directory must not decide a match.
            let mut segments = source.rel.rsplit('/');
            let stem = without_source_extension(segments.next().unwrap_or_default());
            let parents: Vec<_> = segments.collect();
            if let ("index", Some((directory, parents))) = (stem, parents.split_first()) {
                let parents = parents.to_vec();
                by_name
                    .entry(*directory)
                    .or_default()
                    .push(ModuleTail { file, parents });
            }
            by_name
                .entry(stem)
                .or_default()
                .push(ModuleTail { file, parents });
        }
        Self { by_name }
    }

    /// The files other than `from` that share the most last segments with
    /// `specifier`. A tie keeps them all, because any of them can be the module.
    pub(super) fn matching(&self, specifier: &str, from: &Path) -> Vec<PathBuf> {
        let mut segments = specifier.split('/').rev().filter(|part| !part.is_empty());
        let last = without_source_extension(segments.next().unwrap_or_default());
        let parents: Vec<_> = segments.collect();
        let bare = last.trim_start_matches(ALIAS_MARKS);
        let names = [Some(last), (bare != last).then_some(bare)];
        let shared: Vec<_> = names
            .into_iter()
            .flatten()
            .filter_map(|name| self.by_name.get(name))
            .flatten()
            .filter(|tail| tail.file != from)
            .map(|tail| (tail.shared_parents(&parents), tail.file))
            .collect();
        let most = shared.iter().map(|(count, _)| *count).max();
        shared
            .into_iter()
            .filter(|(count, _)| Some(*count) == most)
            .map(|(_, file)| file.to_path_buf())
            .collect()
    }
}

impl ModuleTail<'_> {
    fn shared_parents(&self, parents: &[&str]) -> usize {
        let pairs = self.parents.iter().zip(parents);
        pairs
            .take_while(|(directory, part)| {
                *directory == *part || **directory == part.trim_start_matches(ALIAS_MARKS)
            })
            .count()
    }
}

fn without_source_extension(name: &str) -> &str {
    match name.rsplit_once('.') {
        Some((stem, extension)) if TS_JS_EXTENSIONS.contains(&extension) => stem,
        _ => name,
    }
}

/// True for a specifier that names a file of this project which the resolver did
/// not find, such as an alias that only a bundler knows or a build output. A
/// package, a built-in module, and a file outside the checked scope are none.
pub(super) fn names_a_missing_file<R: ImportResolverFacade>(
    specifier: &str,
    from: &Path,
    load: WorkspaceLoadKind,
    resolver: &R,
    workspace: &IndexedWorkspaceMap,
) -> bool {
    if specifier.contains(':') || resolver.resolve(specifier, from).is_some() {
        return false;
    }
    if specifier.starts_with('#') {
        return !workspace.imports_external_package(specifier, from, load);
    }
    let Some((package, _)) = package_name_and_subpath(specifier) else {
        return true;
    };
    !is_bare_node_builtin(specifier)
        && !workspace.recognizes_specifier_from(specifier, from)
        && !from.ancestors().skip(1).any(|directory| {
            workspace
                .manifest_dependency_names(&directory.join("package.json"))
                .is_some_and(|names| names.contains(&package))
        })
}
