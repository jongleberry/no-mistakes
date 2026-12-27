//! Python imports that look first-party but have no single proven target.

use super::{is_module, locate, LangFactMap, Package};
use crate::codebase::ts_source::relative_slash_path;
use crate::fx::{FxHashMap, FxHashSet};
use ruff_python_stdlib::sys::is_known_standard_library;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Any supported version: only a few old modules differ.
const PYTHON_MINOR: u8 = 13;

pub(super) fn note(
    diags: &mut BTreeMap<String, (PathBuf, bool)>,
    message: String,
    file: &Path,
    candidate: bool,
) {
    diags
        .entry(message)
        .and_modify(|(_, keep)| *keep |= candidate)
        .or_insert_with(|| (file.to_owned(), candidate));
}

/// The folder between the importer and its package that would resolve `import`.
pub(super) fn missing_root<'a>(
    facts: &LangFactMap,
    regular: &FxHashSet<&Path>,
    package: &Package,
    importer: &'a Path,
    import: &str,
) -> Option<&'a Path> {
    importer
        .ancestors()
        .skip(1)
        .take_while(|dir| *dir != package.dir)
        .filter(|dir| !regular.contains(dir))
        .find(|dir| {
            [dir.to_path_buf(), dir.join("src")]
                .iter()
                .filter_map(|dir| locate(facts, dir, import))
                .any(|path| !is_module(import, path) && path != importer)
        })
}

/// The files that an import can mean: the configured ones, and every Python file
/// outside the configured folders. A file inside them without facts could not be
/// read, so listing a folder would not help it.
pub(super) fn module_files<'a>(
    all_files: &'a [PathBuf],
    roots: &[PathBuf],
    facts: &'a LangFactMap,
) -> Vec<&'a Path> {
    let unlisted = all_files.iter().filter(|path| {
        path.extension().is_some_and(|extension| extension == "py")
            && !roots.iter().any(|root| path.starts_with(root))
    });
    let files = facts.files.keys().chain(unlisted);
    files.map(PathBuf::as_path).collect()
}

/// Finds the folders that hold a module which no configured root resolves.
pub(super) struct Holders<'a> {
    root: &'a Path,
    regular: &'a FxHashSet<&'a Path>,
    /// Module files and packages by their last name.
    modules: FxHashMap<&'a str, Vec<&'a Path>>,
}

impl<'a> Holders<'a> {
    pub(super) fn new(
        root: &'a Path,
        regular: &'a FxHashSet<&'a Path>,
        files: &[&'a Path],
    ) -> Self {
        let mut modules: FxHashMap<&str, Vec<&Path>> = FxHashMap::default();
        for &path in files {
            let module = match path.parent() {
                Some(package) if path.ends_with("__init__.py") => package,
                _ => path,
            };
            if let Some(name) = module.file_stem().and_then(|name| name.to_str()) {
                modules.entry(name).or_default().push(module);
            }
        }
        Self {
            root,
            regular,
            modules,
        }
    }

    /// What to report for an `import` that no configured root resolves.
    pub(super) fn missing(
        &self,
        facts: &LangFactMap,
        package: &Package,
        importer: &Path,
        import: &str,
    ) -> Vec<(String, bool)> {
        if let Some(path) = bare_module(facts, package, import).filter(|path| *path != importer) {
            return vec![(unproven(self.root, import, path), true)];
        }
        let dirs = self.unlisted(import).into_iter();
        dirs.map(|dir| (unconfigured(self.root, import, dir), false))
            .collect()
    }

    /// The folders to list for `import`. A library is not in one of them: the
    /// standard library is known by name, `redis.py` is no proof for `redis`,
    /// and a folder inside a package is imported through that package.
    fn unlisted(&self, import: &str) -> BTreeSet<&'a Path> {
        let (top, last) = match import.split_once('.') {
            Some((top, rest)) => (top, rest.rsplit('.').next().unwrap_or(rest)),
            None => (import, import),
        };
        if is_known_standard_library(PYTHON_MINOR, top) {
            return BTreeSet::new();
        }
        let package: PathBuf = import.split('.').collect();
        let file = package.with_extension("py");
        let depth = package.iter().count();
        let named = self.modules.get(last).into_iter().flatten();
        named
            .filter(|path| path.ends_with(&package) || depth > 1 && path.ends_with(&file))
            .filter_map(|path| path.ancestors().nth(depth))
            .filter(|dir| dir.starts_with(self.root))
            .filter(|dir| {
                let mut inside = dir.ancestors().take_while(|dir| *dir != self.root);
                !inside.any(|dir| self.regular.contains(dir))
            })
            // A listed folder brings its `src`, and the tests beside it.
            .map(|dir| match dir.parent() {
                Some(parent) if dir.ends_with("src") && parent != self.root => parent,
                _ => dir,
            })
            .collect()
    }
}

/// The importer's own module that a bare `import` can mean although other files
/// import it through its folder. Then `import redis` can also mean the library.
fn bare_module<'a>(facts: &'a LangFactMap, package: &Package, import: &str) -> Option<&'a Path> {
    let mut own = package.roots.iter().filter(|(dir, _)| *dir == package.dir);
    let by_folder =
        own.next().is_some_and(|(_, modules)| !modules) && own.all(|(_, modules)| !modules);
    if !by_folder || is_known_standard_library(PYTHON_MINOR, import) {
        return None;
    }
    let path = locate(facts, &package.dir, import)?;
    is_module(import, path).then_some(path.as_path())
}

fn unproven(root: &Path, import: &str, module: &Path) -> String {
    let folder = module.parent().and_then(Path::file_name);
    let folder = folder.and_then(|name| name.to_str()).unwrap_or_default();
    format!(
        "`{import}` can be `{}` or a library, because other files import that folder as \
         `{folder}`. So no edge was added. Write `{folder}.{import}` if you mean the file.",
        relative_slash_path(root, module)
    )
}

pub(super) fn ambiguous(root: &Path, import: &str, found: &BTreeSet<&PathBuf>) -> String {
    let files: Vec<String> = found
        .iter()
        .map(|path| format!("`{}`", relative_slash_path(root, path)))
        .collect();
    format!(
        "`{import}` matches {}, so no edge was guessed. List the folder that holds both the \
         importer and the module it means in `tests.python.packages`.",
        files.join(" and ")
    )
}

pub(super) fn unconfigured(root: &Path, import: &str, dir: &Path) -> String {
    let top = import.split('.').next().unwrap_or(import);
    if dir == root {
        return format!(
            "`{top}` is at the repository root and in no configured package, so no edge was \
             added. Add `{top}` to `tests.python.packages`."
        );
    }
    format!(
        "`{top}` is in `{0}`, which is not a configured import root, so no edge was added. \
         Add `{0}` to `tests.python.packages`.",
        relative_slash_path(root, dir)
    )
}
