use super::{resolve_indexed_import, IndexedImportedBinding,ValueFlowResolution, CallableFileIndex, FlowValue, ExportedCallableResolution, BoundArguments, module_export_target, ResolvedCallTarget, CallableResolutionIndexes, ExportResolutionTrace, resolve_exported_callable};

impl ValueFlowResolution<'_, '_> {
    pub(super) fn imported_named_value(
        &mut self,
        path: &std::path::Path,
        file: &CallableFileIndex,
        base: &str,
        binding: &IndexedImportedBinding,
    ) -> FlowValue {
        let imported_value = resolve_indexed_import(self.resolver, path, binding)
            .and_then(|target| {
                self.inputs
                    .graph_files
                    .visible_path(&target)
                    .map(std::path::Path::to_path_buf)
            })
            .map(|target| {
                if self.cache.ownership_callbacks
                    && binding.kind == crate::codebase::dependencies::extract::ImportedBindingKind::Namespace
                {
                    return ExportedCallableResolution::Namespace(target);
                }
                self.resolve_value_export(&target, &binding.imported, self.indexes)
            });
        match imported_value {
            Some(ExportedCallableResolution::Namespace(file)) if self.cache.ownership_callbacks => {
                FlowValue::CallbackNamespace {
                    file,
                    specifier: binding.specifier.clone(),
                    export_path: if binding.kind == crate::codebase::dependencies::extract::ImportedBindingKind::Namespace {
                        String::new()
                    } else {
                        binding.imported.clone()
                    },
                }
            }
            Some(ExportedCallableResolution::Value(target, local)) => {
                let value = self.named(&target, &local, Some(0), u32::MAX, None, None);
                // Keep the export identity for assertion selectors while
                // carrying the opaque bind layout through later factories.
                if self.cache.ownership_callbacks
                    && matches!(value.executor(), FlowValue::Unknown | FlowValue::Choice(_))
                {
                    return value.map_executor(|_| FlowValue::Bound {
                        target: Box::new(self.imported_value(file, base)),
                        arguments: vec![BoundArguments::Opaque],
                    });
                }
                value.map_executor(|value| match value {
                    FlowValue::Callable {
                        file: target,
                        scope,
                        id,
                    } => FlowValue::Target(
                        module_export_target(&self.inputs.interner, file, base, Some((target, scope)), Some(id))
                            .expect("import binding"),
                    ),
                    FlowValue::Returned {
                        factory, executor, ..
                    } => {
                        let receiver = match self.imported_value(file, base) {
                            FlowValue::Target(target) => Some(target),
                            _ => None,
                        };
                        FlowValue::Returned {
                            factory,
                            executor,
                            receiver,
                        }
                    }
                    value @ (FlowValue::Promise(_)
                    | FlowValue::CallbackNamespace { .. }
                    | FlowValue::Bound { .. }
                    | FlowValue::Uncallable) => value,
                    _ => self.imported_value(file, base),
                })
            }
            Some(ExportedCallableResolution::Callable(target, scope, id)) => FlowValue::Target(
                module_export_target(&self.inputs.interner, file, base, Some((target, scope)), id)
                    .expect("import binding"),
            ),
            Some(ExportedCallableResolution::ExternalNamespace(specifier)) => {
                FlowValue::Target(ResolvedCallTarget::ModuleExport {
                    specifier: self.inputs.interner.intern_str(specifier),
                    export_path: self.inputs.interner.intern_str(""),
                    repository_target: None,
                    callable_id: None,
                })
            }
            Some(ExportedCallableResolution::ExternalModuleExport(specifier, export_path)) => {
                FlowValue::Target(ResolvedCallTarget::ModuleExport {
                    specifier: self.inputs.interner.intern_str(specifier),
                    export_path: self.inputs.interner.intern_str(export_path),
                    repository_target: None,
                    callable_id: None,
                })
            }
            Some(ExportedCallableResolution::Ambiguous(_)
                | ExportedCallableResolution::Unknown | ExportedCallableResolution::Absent
                | ExportedCallableResolution::Namespace(_))
                if binding.kind
                    != crate::codebase::dependencies::extract::ImportedBindingKind::Namespace =>
            {
                FlowValue::Unknown
            }
            _ => self.imported_value(file, base),
        }
    }

    pub(super) fn resolve_value_export(
        &mut self,
        file: &std::path::Path,
        export: &str,
        indexes: &CallableResolutionIndexes,
    ) -> ExportedCallableResolution {
        let mut trace = ExportResolutionTrace::default();
        let resolved = resolve_exported_callable(
            self.inputs, self.facts, self.resolver, file, export, indexes, &mut trace,
        );
        if self.cache.ownership_callbacks {
            self.callback_failures.extend(trace.failures);
        }
        resolved
    }
}
