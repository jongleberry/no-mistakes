//! Intra-package "production reachable" file closure.
//!
//! Seeds from files outside the package that import one of its files by
//! package name, subpath or tsconfig alias (excluding test-only importers),
//! then follows relative, self-reference and tsconfig `paths` or `baseUrl`
//! imports that stay inside the package.

use super::{discovery, specifier};
use globset::GlobSet;
use no_mistakes_core::codebase::dependencies::extract::ImportKind;
use no_mistakes_core::codebase::dependencies::graph::TsFactLookup;
use no_mistakes_core::codebase::ts_resolver::{
    is_declaration_path, normalize_path, ScopedImportResolver,
};
use no_mistakes_core::codebase::workspaces::WorkspaceMap;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

const RESOLVE_EXTENSIONS: &[&str] = &[".mts", ".ts", ".tsx", ".mjs", ".js", ".jsx", ".cts", ".cjs"];
const INDEX_BASENAMES: &[&str] = &[
    "index.mts",
    "index.ts",
    "index.tsx",
    "index.mjs",
    "index.js",
    "index.jsx",
    "index.cts",
    "index.cjs",
];

pub(super) struct FileImport {
    pub(super) line: u32,
    pub(super) specifier: String,
    pub(super) kind: ImportKind,
}

mod prepared;
pub(super) use prepared::PreparedReachability;

/// Borrow literal import facts, including recovered syntax and failure entries.
/// Missing demand is an ownership error, never permission to parse again.
pub(super) fn file_imports(
    file: &Path,
    facts: &dyn TsFactLookup,
) -> anyhow::Result<Vec<FileImport>> {
    let imports = facts.get_production_imports(file).ok_or_else(|| {
        anyhow::anyhow!(
            "missing prepared production import facts for {}",
            file.display()
        )
    })?;
    Ok(imports
        .iter()
        .filter(|import| !import.computed)
        .map(|import| FileImport {
            line: import.line,
            specifier: import.specifier.clone(),
            kind: import.kind,
        })
        .collect())
}

/// Inputs shared across every package's reachability walk within one rule
/// application, computed once for every in-scope file.
pub(super) struct ReachabilityContext<'a> {
    pub(super) root: &'a Path,
    pub(super) workspace: &'a WorkspaceMap,
    pub(super) imports_by_file: &'a HashMap<PathBuf, Vec<FileImport>>,
    pub(super) owners: &'a HashMap<PathBuf, PathBuf>,
    pub(super) test_globset: &'a GlobSet,
    pub(super) visible: &'a no_mistakes_core::fx::PathSet,
    /// The request's resolver. It sees every checked file, so a caller that
    /// needs the `workspaceRoots` bound applies `visible` to its answer.
    pub(super) resolver: &'a ScopedImportResolver<'a>,
}

impl ReachabilityContext<'_> {
    /// Whether a tsconfig alias maps `import_specifier` to a file of the
    /// importer's own package, which is never a `package.json` question.
    pub(super) fn is_own_file(
        &self,
        file: &Path,
        import_specifier: &str,
        package_dir: &Path,
    ) -> bool {
        !specifier::is_relative(import_specifier)
            && shared_target(self.resolver, file, import_specifier)
                .and_then(|target| discovery::nearest_package_dir(self.workspace, &target))
                .is_some_and(|owner| owner == package_dir)
    }
}

/// Files of the package rooted at `package_dir` that are reachable from
/// production entry points.
pub(super) fn production_reachable_files(
    relationships: &PreparedReachability,
    package_dir: &Path,
    package_files: &HashSet<PathBuf>,
) -> HashSet<PathBuf> {
    let mut reachable = HashSet::new();
    let mut queue = VecDeque::new();
    if let Some(seeds) = relationships.external_seeds.get(package_dir) {
        for target in seeds {
            if package_files.contains(target) && reachable.insert(target.clone()) {
                queue.push_back(target.clone());
            }
        }
    }
    while let Some(file) = queue.pop_front() {
        let Some(adjacent) = relationships.edges.forward_neighbors(&file) else {
            continue;
        };
        for (target, _) in adjacent {
            if package_files.contains(target) && reachable.insert(target.clone()) {
                queue.push_back(target.clone());
            }
        }
    }
    reachable
}

/// An existing file at the literal path and a package's own `exports` are what
/// Node loads, so they win. The shared resolver answers the rest: `.js` written
/// for a `.ts` source, tsconfig `paths` and `baseUrl`.
fn resolve_target(
    ctx: &ReachabilityContext<'_>,
    file: &Path,
    import_specifier: &str,
    load: no_mistakes_core::codebase::workspace_resolution::WorkspaceLoadKind,
) -> Option<PathBuf> {
    if specifier::is_relative(import_specifier) {
        resolve_relative(file, import_specifier, ctx.visible)
    } else {
        ctx.workspace.resolve_specifier_from_file_visible_for_load(
            import_specifier,
            file,
            ctx.visible,
            load,
        )
    }
    .or_else(|| {
        shared_target(ctx.resolver, file, import_specifier)
            .filter(|target| ctx.visible.contains(target))
    })
}

/// A declaration file describes a module that is loaded from somewhere else,
/// so it does not say which runtime file the specifier reaches.
fn shared_target(
    resolver: &ScopedImportResolver<'_>,
    file: &Path,
    import_specifier: &str,
) -> Option<PathBuf> {
    resolver
        .resolve(import_specifier, file)
        .map(|target| normalize_path(&target))
        .filter(|target| !is_declaration_path(target))
}

fn resolve_relative(
    file: &Path,
    specifier: &str,
    visible: &no_mistakes_core::fx::PathSet,
) -> Option<PathBuf> {
    let dir = file.parent()?;
    try_resolve(&normalize_path(&dir.join(specifier)), visible)
}

fn try_resolve(candidate: &Path, visible: &no_mistakes_core::fx::PathSet) -> Option<PathBuf> {
    if visible.contains(candidate) {
        return Some(candidate.to_path_buf());
    }
    for ext in RESOLVE_EXTENSIONS {
        let mut with_ext = candidate.as_os_str().to_os_string();
        with_ext.push(ext);
        let with_ext = PathBuf::from(with_ext);
        if visible.contains(&with_ext) {
            return Some(with_ext);
        }
    }
    for name in INDEX_BASENAMES {
        let index_path = candidate.join(name);
        if visible.contains(&index_path) {
            return Some(index_path);
        }
    }
    None
}

#[cfg(test)]
mod tests;
