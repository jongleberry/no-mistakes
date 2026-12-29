mod names;

use self::names::Names;
use super::export_index::{star_source, ExportIndex};
use super::origin::resolve_export_source;
use super::unresolved::{names_a_missing_file, ModuleTails};
use super::SourceFile;
use crate::codebase::ts_resolver::ImportResolverFacade;
use crate::codebase::ts_source::FrozenPathRemapper;
use crate::codebase::ts_symbols::{Export, ExportForm, ExportKind, ANY_NAME};
use crate::codebase::workspace_resolution::{IndexedWorkspaceMap, WorkspaceLoadKind};
use crate::fx::{FxHashMap, FxHashSet};
use anyhow::{Context, Result};
use no_mistakes_ts_facts::extract::ImportKind;
use std::cell::OnceCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// Marks the CommonJS exports that are no API names: keys that hold literal data,
/// also when they are read, and names that no other checked file reads, as when a
/// tool that loads a module by its path chose them. `module.exports = require()`
/// is never marked.
pub(super) fn mark_unread_commonjs<R: ImportResolverFacade>(
    checked: &[PathBuf],
    files: &mut HashMap<PathBuf, SourceFile>,
    resolver: &R,
    workspace: &IndexedWorkspaceMap,
    remapper: &FrozenPathRemapper,
) -> Result<()> {
    if files
        .values()
        .all(|file| file.symbols.commonjs_exports == 0)
    {
        return Ok(());
    }
    let mut read = FxHashMap::default();
    let mut targets = FxHashMap::default();
    let mut indexes = FxHashMap::default();
    let tails = OnceCell::new();
    for reader in checked.iter().filter_map(|path| files.get(path)) {
        let search = ReadSearch {
            reader,
            files,
            resolver,
            workspace,
            remapper,
            seen: FxHashSet::default(),
            targets: &mut targets,
            tails: &tails,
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
                let is_read = |names: &Names| {
                    names.externally_read(ANY_NAME) || names.externally_read(&exports[*index].name)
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

/// The modules that each specifier in a file can name. More than one only when it
/// does not resolve.
type Targets<'f> = FxHashMap<(&'f Path, &'f str, ImportKind), Rc<[PathBuf]>>;

struct ReadSearch<'a, 'f, R: ImportResolverFacade> {
    reader: &'f SourceFile,
    files: &'f HashMap<PathBuf, SourceFile>,
    resolver: &'a R,
    workspace: &'a IndexedWorkspaceMap,
    remapper: &'a FrozenPathRemapper,
    seen: FxHashSet<(PathBuf, Vec<String>)>,
    targets: &'a mut Targets<'f>,
    tails: &'a OnceCell<ModuleTails<'f>>,
    indexes: &'a mut FxHashMap<&'f Path, Rc<ExportIndex<'f>>>,
    read: &'a mut FxHashMap<PathBuf, Names>,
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
        let key = (from, source, kind);
        let known = self.targets.get(&key).cloned();
        let targets = known.unwrap_or_else(|| self.resolve(from, source, kind));
        self.targets.insert(key, Rc::clone(&targets));
        for target in targets.iter() {
            self.read_name(target, path);
        }
    }

    fn resolve(&self, from: &Path, source: &str, kind: ImportKind) -> Rc<[PathBuf]> {
        let (resolver, workspace) = (self.resolver, self.workspace);
        let load = WorkspaceLoadKind::from(kind);
        let target = resolve_export_source(source, from, resolver, workspace, self.remapper, load);
        if target.is_none() && names_a_missing_file(source, from, load, resolver, workspace) {
            let tails = self.tails.get_or_init(|| ModuleTails::new(self.files));
            return tails.matching(source, from).into();
        }
        target.into_iter().collect()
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
        let names = self.read.entry(target.to_path_buf()).or_default();
        if !names.should_follow(name, rest.is_empty(), target != self.reader.path) {
            return;
        }
        #[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
        tests::record_traversal();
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

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
