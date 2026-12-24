//! `import()` and `require()` paths built at run time, which may load the
//! queried file without giving it an edge.

use super::{QueryDiagnostics, QueryIncompleteFile};
use crate::codebase::dependencies::extract::ImportKind;
use crate::codebase::queries::shared::rel_str;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::facts::TsFactMap;
use std::path::{Path, PathBuf};

impl QueryDiagnostics {
    /// Marks each scanned file whose computed load may name `target`.
    pub(crate) fn record_computed_loads(
        &mut self,
        files: &[PathBuf],
        facts: &TsFactMap,
        target: &Path,
        root: &Path,
    ) {
        for file in files.iter().filter(|file| file.as_path() != target) {
            let loads_target = facts.get(file).is_some_and(|facts| {
                facts.imports.iter().any(|import| {
                    import.computed
                        && matches!(import.kind, ImportKind::Dynamic | ImportKind::Require)
                        && may_load(file, &import.specifier, target)
                })
            });
            let rel = rel_str(file, root);
            if !loads_target || self.incomplete_files.iter().any(|entry| entry.file == rel) {
                continue;
            }
            self.incomplete_files.push(QueryIncompleteFile {
                file: rel,
                reason: "computed-import",
                message: "An import() or require() builds its path at run time; reverse results \
                          may omit its target"
                    .into(),
            });
        }
        self.incomplete_files.sort_by(|a, b| a.file.cmp(&b.file));
        self.partial = !self.incomplete_files.is_empty();
    }

    /// Marks each file whose `import.meta.glob` could not be fully matched.
    /// Its targets are unknown, so it may load the queried file invisibly.
    pub(crate) fn record_unresolved_glob_loaders(
        &mut self,
        loaders: &[std::sync::Arc<Path>],
        target: &Path,
        root: &Path,
    ) {
        for loader in loaders {
            if loader.as_ref() as &Path == target {
                continue;
            }
            let rel = rel_str(loader, root);
            if self.incomplete_files.iter().any(|entry| entry.file == rel) {
                continue;
            }
            self.incomplete_files.push(QueryIncompleteFile {
                file: rel,
                reason: "unresolved-glob",
                message: "An import.meta.glob pattern cannot be fully resolved; reverse results \
                          may omit its targets"
                    .into(),
            });
        }
        self.incomplete_files.sort_by(|a, b| a.file.cmp(&b.file));
        self.partial = !self.incomplete_files.is_empty();
    }
}

/// Only a template that starts with a relative path narrows the targets. Any
/// other computed path (a variable, a concatenation, an alias) may name any file.
fn may_load(importer: &Path, specifier: &str, target: &Path) -> bool {
    let Some((fixed, _)) = specifier.split_once("${}") else {
        return true;
    };
    if !fixed.starts_with("./") && !fixed.starts_with("../") {
        return true;
    }
    let (folder, start) = fixed.rsplit_once('/').unwrap_or((fixed, ""));
    let base = importer.parent().unwrap_or(importer).join(folder);
    target
        .strip_prefix(normalize_path(&base))
        .is_ok_and(|rest| {
            rest.as_os_str()
                .as_encoded_bytes()
                .starts_with(start.as_bytes())
        })
}
