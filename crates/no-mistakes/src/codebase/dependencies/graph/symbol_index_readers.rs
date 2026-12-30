use crate::codebase::ts_source::module_facts::ModuleRead;

/// A file that reads module exports or re-exports them through `export *`.
struct ModuleReader {
    file: Arc<Path>,
    kind: EdgeKind,
    usage: ModuleUse,
    /// See [`ModuleRead::mocked`].
    mocked: bool,
}

#[derive(Clone)]
enum ModuleUse {
    /// The exports it reads; `None` when it may read any of them.
    Reads(Option<Box<[Arc<str>]>>),
    /// `*` for `export *`, `ns` for `export * as ns`.
    Reexports(Arc<str>),
}

include!("symbol_module_targets.rs");

struct ModuleReaders<'a, 'b> {
    buckets: &'a mut SourceBuckets,
    intern: &'a mut SymbolIndexInterner,
    file: &'a Arc<Path>,
    resolve: &'a ResolveRead<'a, 'b>,
}

impl ModuleReaders<'_, '_> {
    fn insert(&mut self, specifier: &str, kind: ImportKind, usage: ModuleUse, mocked: bool) {
        for (target, kind) in (self.resolve)(specifier, kind).into_iter().flatten() {
            let reader = ModuleReader {
                file: self.file.clone(),
                kind,
                usage: usage.clone(),
                mocked,
            };
            self.buckets
                .entry(self.intern.path(target))
                .or_default()
                .push(SourceBucketEntry::Reader(reader));
        }
    }

    fn insert_reads(
        &mut self,
        file: &crate::codebase::ts_source::facts::TsFileFacts,
        symbols: &crate::codebase::ts_symbols::FileSymbols,
    ) {
        let reads = &file.module_reads;
        for read in reads {
            let names = read.names.as_ref();
            let names = names.map(|names| names.iter().map(|n| self.intern.string(n)).collect());
            let usage = ModuleUse::Reads(names);
            self.insert(&read.specifier, read.kind, usage, read.mocked);
        }
        // A whole-module import the module facts do not cover may read any export.
        for import in symbols.imports.iter().filter(|import| import.imported == "*") {
            let covered = |read: &ModuleRead| {
                read.specifier == import.source
                    && (read.namespace.as_ref() == Some(&import.local)
                        || (import.is_require && read.kind == ImportKind::Require))
            };
            if !reads.iter().any(covered) {
                let usage = ModuleUse::Reads(None);
                self.insert(&import.source, import.import_kind(), usage, false);
            }
        }
        for import in file.jsdoc.symbol_imports.iter().filter(|i| i.imported == "*") {
            let names = import
                .members
                .as_ref()
                .map(|names| names.iter().map(|n| self.intern.string(n)).collect());
            let usage = ModuleUse::Reads(names);
            self.insert(&import.source, ImportKind::Type, usage, false);
        }
    }

    /// Records `export *` with the names the barrel exports itself, which the
    /// star never overrides. A type-only export leaves a value of the same
    /// name forwarded at runtime.
    fn insert_barrel(&mut self, symbols: &crate::codebase::ts_symbols::FileSymbols) {
        let mut star = false;
        for export in &symbols.exports {
            if let ExportKind::ReExport { source, imported } = &export.kind {
                if imported == "*" {
                    let name = self.intern.string(&export.name);
                    let usage = ModuleUse::Reexports(name);
                    self.insert(source, export.import_kind(), usage, false);
                    star |= export.name == "*";
                }
            }
        }
        if star {
            let entries = self.buckets.entry(self.file.clone()).or_default();
            for export in symbols.exports.iter().filter(|export| !export.is_type_only) {
                let name = self.intern.string(&export_symbol_name(export));
                entries.push(SourceBucketEntry::BarrelExport(name));
            }
        }
    }
}

impl SymbolIndex {
    /// Files that load all of `source` and may read `symbol` from it.
    fn readers_of<'a>(
        &'a self,
        source: &Path,
        symbol: &'a str,
    ) -> impl Iterator<Item = (&'a Arc<Path>, EdgeKind)> {
        self.module_readers(source).filter_map(move |reader| {
            let ModuleUse::Reads(names) = &reader.usage else {
                return None;
            };
            let names = names.as_deref();
            names
                .is_none_or(|names| names.iter().any(|name| name.as_ref() == symbol))
                .then_some((&reader.file, reader.kind))
        })
    }

    /// Files that load all of `source` and whose read passes `wanted`: the
    /// export names read, or `None` when any export may be read. A load that
    /// only names or types a mocked module is left out.
    pub(crate) fn loading_files<'a>(
        &'a self,
        source: &Path,
        wanted: impl Fn(Option<&[Arc<str>]>) -> bool + 'a,
    ) -> impl Iterator<Item = &'a Path> {
        self.module_readers(source).filter_map(move |reader| {
            let ModuleUse::Reads(names) = &reader.usage else {
                return None;
            };
            (!reader.mocked && wanted(names.as_deref())).then_some(reader.file.as_ref())
        })
    }

    /// Barrels that re-export all of `source`, with the name each one gives
    /// `symbol`. `export *` keeps the name, except `default` and the names the
    /// barrel exports itself.
    fn star_barrels_of<'a>(
        &'a self,
        source: &Path,
        symbol: &'a Arc<str>,
    ) -> impl Iterator<Item = (&'a Arc<Path>, &'a Arc<str>, EdgeKind)> {
        self.module_readers(source).filter_map(move |reader| {
            let ModuleUse::Reexports(exported) = &reader.usage else {
                return None;
            };
            if exported.as_ref() != "*" {
                return Some((&reader.file, exported, reader.kind));
            }
            let barrel = self.sources.get(&reader.file);
            let own = barrel.is_some_and(|index| index.barrel_exports.contains(symbol));
            (symbol.as_ref() != "default" && !own).then_some((&reader.file, symbol, reader.kind))
        })
    }

    fn module_readers(&self, source: &Path) -> impl Iterator<Item = &ModuleReader> {
        let index = self.sources.get(source);
        index.into_iter().flat_map(|index| &index.readers)
    }

    /// Every file that imports `source` by name, or loads or re-exports all of it.
    fn known_importers(&self, source: &Path) -> FxHashSet<&Path> {
        let readers = self.module_readers(source);
        self.symbol_importing_files(source)
            .chain(readers.map(|reader| reader.file.as_ref()))
            .collect()
    }

    /// Direct file consumers, including loads without a named binding.
    pub fn file_importers(&self, source: &Path) -> Vec<PathBuf> {
        self.sources
            .get(source)
            .map(|index| {
                index
                    .file_importers
                    .iter()
                    .map(|path| path.to_path_buf())
                    .collect()
            })
            .unwrap_or_default()
    }
}
