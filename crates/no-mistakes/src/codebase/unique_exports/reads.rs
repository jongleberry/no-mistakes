use super::export_index::{star_source, ExportIndex};
use super::origin::resolve_export_source;
use super::SourceFile;
use crate::codebase::ts_resolver::ImportResolverFacade;
use crate::codebase::ts_source::FrozenPathRemapper;
use crate::codebase::ts_symbols::{Export, ExportForm, ExportKind, ANY_NAME};
use crate::codebase::workspace_resolution::{WorkspaceLoadKind, WorkspaceMap};
use anyhow::{Context, Result};
use no_mistakes_ts_facts::extract::ImportKind;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// Marks the CommonJS exports that no other checked file reads by name. A tool
/// that loads a module by its path chose its names, so they are no API names.
pub(super) fn mark_unread_commonjs<R: ImportResolverFacade>(
    checked: &[PathBuf],
    files: &mut HashMap<PathBuf, SourceFile>,
    resolver: &R,
    workspace: &WorkspaceMap,
    remapper: &FrozenPathRemapper,
) -> Result<()> {
    if files
        .values()
        .all(|file| file.symbols.commonjs_exports == 0)
    {
        return Ok(());
    }
    let mut read = HashMap::new();
    let mut targets = HashMap::new();
    let mut indexes = HashMap::new();
    for reader in checked.iter().filter_map(|path| files.get(path)) {
        let search = ReadSearch {
            reader,
            files,
            resolver,
            workspace,
            remapper,
            seen: HashSet::new(),
            targets: &mut targets,
            indexes: &mut indexes,
            read: &mut read,
        };
        search.collect()?;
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
    Ok(())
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
    indexes: &'a mut HashMap<&'f Path, Rc<ExportIndex<'f>>>,
    read: &'a mut HashMap<PathBuf, HashSet<String>>,
}

impl<'f, R: ImportResolverFacade> ReadSearch<'_, 'f, R> {
    fn collect(mut self) -> Result<()> {
        let reader = self.reader;
        let reads = reader.symbols.member_reads.as_ref();
        // Without them every CommonJS duplicate would pass.
        let reads =
            reads.with_context(|| format!("missing member reads for {}", reader.path.display()))?;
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
        for read in &reads.names {
            self.follow(&reader.path, &read.source, read.import_kind(), &read.path);
        }
        Ok(())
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
        let index = self.indexes.entry(&file.path);
        let index = index.or_insert_with(|| Rc::new(ExportIndex::new(&file.symbols.exports)));
        let index = Rc::clone(index);
        let exports = index.read(name);
        for export in exports {
            self.follow_export(file, export, rest);
        }
        if exports.is_empty() || name == ANY_NAME {
            for (export, source) in &index.stars {
                self.follow(&file.path, source, export.import_kind(), path);
            }
        }
        // Also for a name that the file defines, because a spread can replace it.
        let passed_on = file.symbols.member_reads.as_ref();
        let passed_on = passed_on.map_or(&[][..], |reads| &reads.passed_on);
        for passed in passed_on {
            if let Some(rest) = path.strip_prefix(passed.within.as_slice()) {
                let path = [passed.path.as_slice(), rest].concat();
                self.follow(&file.path, &passed.source, passed.import_kind(), &path);
            }
        }
        // The default import of a CommonJS module is its whole `module.exports`.
        if name == "default" && (file.symbols.commonjs_exports > 0 || !passed_on.is_empty()) {
            self.read_name(target, rest);
        }
    }
}
