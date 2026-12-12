use super::*;

impl ValueFlowResolution<'_, '_> {
    pub(super) fn imported_named_value(
        &mut self,
        path: &std::path::Path,
        file: &CallableFileIndex,
        base: &str,
        binding: &crate::codebase::dependencies::extract::ImportedBinding,
        selected: Option<&str>,
    ) -> FlowValue {
        let imported_value = self
            .resolver
            .resolve(&binding.specifier, path)
            .and_then(|target| {
                self.inputs
                    .graph_files
                    .visible_path(&target)
                    .map(std::path::Path::to_path_buf)
            })
            .map(|target| {
                // Trace only the selected namespace export. Resolving "*" would
                // visit unrelated stars even when an explicit export wins.
                let namespace = self.cache.ownership_callbacks
                    && binding.kind == crate::codebase::dependencies::extract::ImportedBindingKind::Namespace;
                let export = if namespace {
                    let Some(member) = selected else {
                        return ExportedCallableResolution::Namespace(target);
                    };
                    member
                } else {
                    &binding.imported
                };
                let mut trace = ExportResolutionTrace::default();
                let resolved = resolve_exported_callable(
                    self.inputs,
                    self.facts,
                    self.resolver,
                    &target,
                    export,
                    self.indexes,
                    &mut trace,
                );
                if self.cache.ownership_callbacks {
                    self.callback_failures.extend(trace.failures);
                }
                // The caller projects the member onto the namespace value.
                if namespace { ExportedCallableResolution::Namespace(target) } else { resolved }
            });
        match imported_value {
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
                        module_export_target(file, base, Some((target, scope)), Some(id))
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
                    | FlowValue::Bound { .. }
                    | FlowValue::Uncallable) => value,
                    _ => self.imported_value(file, base),
                })
            }
            Some(ExportedCallableResolution::Callable(target, scope, id)) => FlowValue::Target(
                module_export_target(file, base, Some((target, scope)), id)
                    .expect("import binding"),
            ),
            Some(ExportedCallableResolution::ExternalNamespace(specifier)) => {
                FlowValue::Target(ResolvedCallTarget::ModuleExport {
                    specifier,
                    export_path: String::new(),
                    repository_target: None,
                    callable_id: None,
                })
            }
            Some(ExportedCallableResolution::ExternalModuleExport(specifier, export_path)) => {
                FlowValue::Target(ResolvedCallTarget::ModuleExport {
                    specifier,
                    export_path,
                    repository_target: None,
                    callable_id: None,
                })
            }
            Some(ExportedCallableResolution::Unknown | ExportedCallableResolution::Absent
                | ExportedCallableResolution::Namespace(_))
                if binding.kind
                    != crate::codebase::dependencies::extract::ImportedBindingKind::Namespace =>
            {
                FlowValue::Unknown
            }
            _ => self.imported_value(file, base),
        }
    }
}
