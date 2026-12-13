#[derive(Clone)]
struct IndexedImportedBinding {
    binding: ImportedBinding,
    load_kind: ImportKind,
}

impl std::ops::Deref for IndexedImportedBinding {
    type Target = ImportedBinding;

    fn deref(&self) -> &Self::Target {
        &self.binding
    }
}

fn resolve_indexed_import(
    resolver: &dyn ImportResolution,
    path: &std::path::Path,
    binding: &IndexedImportedBinding,
) -> Option<std::path::PathBuf> {
    resolver.resolve_for_load(&binding.specifier, path, binding.load_kind)
}
