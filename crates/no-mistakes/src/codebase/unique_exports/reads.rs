use super::origin::resolve_export_source;
use super::SourceFile;
use crate::codebase::ts_resolver::ImportResolverFacade;
use crate::codebase::ts_source::FrozenPathRemapper;
use crate::codebase::ts_symbols::{Export, ExportForm, ExportKind, ANY_NAME};
use crate::codebase::workspace_resolution::{WorkspaceLoadKind, WorkspaceMap};
use no_mistakes_ts_facts::extract::ImportKind;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Marks the CommonJS exports that no other checked file reads by name. A tool
/// that loads a module by its path chose its names, so they are no API names.
pub(super) fn mark_unread_commonjs<R: ImportResolverFacade>(
    checked: &[PathBuf],
    files: &mut HashMap<PathBuf, SourceFile>,
    resolver: &R,
    workspace: &WorkspaceMap,
    remapper: &FrozenPathRemapper,
) {
    if files
        .values()
        .all(|file| file.symbols.commonjs_exports == 0)
    {
        return;
    }
    let mut read = HashMap::new();
    let mut targets = HashMap::new();
    for reader in checked.iter().filter_map(|path| files.get(path)) {
        let search = ReadSearch {
            reader,
            files,
            resolver,
            workspace,
            remapper,
            seen: HashSet::new(),
            targets: &mut targets,
            read: &mut read,
        };
        search.collect();
    }
    for (path, file) in files {
        let exports = &file.symbols.exports;
        let names = read.get(path);
        file.uncounted = (exports.len() - file.symbols.commonjs_exports..exports.len())
            .filter(|index| {
                let is_read = |names: &HashSet<String>| {
                    names.contains(ANY_NAME) || names.contains(&exports[*index].name)
                };
                star_source(&exports[*index]).is_none()
                    && (file.symbols.export_forms.get(index) == Some(&ExportForm::InlineData)
                        || !names.is_some_and(is_read))
            })
            .collect();
    }
}

/// Longer paths only come from modules that pass each other on in a cycle.
const MAX_PATH: usize = 16;

/// The resolved module of each specifier in a file.
type Targets<'f> = HashMap<(&'f Path, &'f str, ImportKind), Option<PathBuf>>;

struct ReadSearch<'a, 'f, R: ImportResolverFacade> {
    reader: &'f SourceFile,
    files: &'f HashMap<PathBuf, SourceFile>,
    resolver: &'a R,
    workspace: &'a WorkspaceMap,
    remapper: &'a FrozenPathRemapper,
    seen: HashSet<(PathBuf, Vec<String>)>,
    targets: &'a mut Targets<'f>,
    read: &'a mut HashMap<PathBuf, HashSet<String>>,
}

impl<'f, R: ImportResolverFacade> ReadSearch<'_, 'f, R> {
    fn collect(mut self) {
        let reader = self.reader;
        for import in reader
            .symbols
            .imports
            .iter()
            .filter(|import| import.imported != "*")
        {
            let path = [import.imported.clone()];
            self.follow(&reader.path, &import.source, import.import_kind(), &path);
        }
        for export in &reader.symbols.exports {
            self.follow_export(reader, export, &[]);
        }
        for read in &reader.symbols.module_reads {
            self.follow(&reader.path, &read.source, read.import_kind(), &read.path);
        }
    }

    fn follow(&mut self, from: &'f Path, source: &'f str, kind: ImportKind, path: &[String]) {
        if path.is_empty() || path.len() > MAX_PATH {
            return;
        }
        let resolve = || {
            resolve_export_source(
                source,
                from,
                self.resolver,
                self.workspace,
                self.remapper,
                WorkspaceLoadKind::from(kind),
            )
        };
        let target = self
            .targets
            .entry((from, source, kind))
            .or_insert_with(resolve)
            .clone();
        if let Some(target) = target {
            self.read_name(&target, path);
        }
    }

    /// Follows the re-export behind `export`, with `rest` read from its value.
    fn follow_export(&mut self, file: &'f SourceFile, export: &'f Export, rest: &[String]) {
        if let ExportKind::ReExport { source, imported } = &export.kind {
            let name = (imported != "*").then(|| imported.clone());
            let path: Vec<_> = name.into_iter().chain(rest.iter().cloned()).collect();
            self.follow(&file.path, source, export.import_kind(), &path);
        }
    }

    fn read_name(&mut self, target: &Path, path: &[String]) {
        let files = self.files;
        let (Some((name, rest)), Some(file)) = (path.split_first(), files.get(target)) else {
            return;
        };
        if !self.seen.insert((target.to_path_buf(), path.to_vec())) {
            return;
        }
        if target != self.reader.path {
            self.read
                .entry(target.to_path_buf())
                .or_default()
                .insert(name.clone());
        }
        let is_default = name == "default";
        let mut found = false;
        for export in &file.symbols.exports {
            let named = export.name == *name || (is_default && export.kind == ExportKind::Default);
            if star_source(export).is_none() && (named || name == ANY_NAME) {
                found |= named;
                self.follow_export(file, export, rest);
            }
        }
        if !found {
            for export in &file.symbols.exports {
                if let Some(source) = star_source(export) {
                    self.follow(&file.path, source, export.import_kind(), path);
                }
            }
        }
        // Also for a name that the file defines, because a spread can replace it.
        for passed in &file.symbols.passed_on {
            if let Some(rest) = path.strip_prefix(passed.within.as_slice()) {
                let path = [passed.path.as_slice(), rest].concat();
                self.follow(&file.path, &passed.source, passed.import_kind(), &path);
            }
        }
        // The default import of a CommonJS module is its whole `module.exports`.
        let is_commonjs = file.symbols.commonjs_exports > 0 || !file.symbols.passed_on.is_empty();
        if is_default && is_commonjs {
            self.read_name(target, rest);
        }
    }
}

/// The module of `export * from` and `module.exports = require()`.
pub(super) fn star_source(export: &Export) -> Option<&str> {
    match &export.kind {
        ExportKind::ReExport { source, imported } if export.name == "*" && imported == "*" => {
            Some(source)
        }
        _ => None,
    }
}
