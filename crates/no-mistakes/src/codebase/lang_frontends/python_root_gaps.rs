//! Python imports that look first-party but have no single proven target.

use super::{is_module, locate, LangFactMap, Package};
use crate::codebase::ts_source::relative_slash_path;
use crate::fx::FxHashSet;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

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
    format!(
        "`{top}` is in `{0}`, which is not a configured import root, so no edge was added. \
         Add `{0}` to `tests.python.packages`.",
        relative_slash_path(root, dir)
    )
}
