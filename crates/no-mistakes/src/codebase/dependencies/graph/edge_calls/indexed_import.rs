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

fn index_awaited_imports(file: &TsFileFacts) -> ScopedNameMap<IndexedImportedBinding> {
    index_scoped_names(
        file.value_flow
            .awaited_imports
            .iter()
            .map(|(scope, binding)| {
                (
                    (*scope, binding.local.clone()),
                    IndexedImportedBinding {
                        binding: binding.clone(),
                        load_kind: ImportKind::Dynamic,
                    },
                )
            }),
    )
}

fn awaited_binding<'a>(
    file: &'a CallableFileIndex,
    call: &FunctionCall,
    local: &str,
) -> Option<&'a IndexedImportedBinding> {
    let scope = call.callee_binding_scope?;
    let binding = scoped_name(&file.awaited, scope, local)?;
    let value = scoped_name(&file.values.bindings, scope, local)?;
    // A closure written before the declaration can run after initialization.
    let live = call.offset >= value.declared_at
        || (call.caller_id != value.owner
            && caller_runs_after(call.caller_id, &file.invocation_offsets, value.declared_at));
    live.then_some(binding)
}
