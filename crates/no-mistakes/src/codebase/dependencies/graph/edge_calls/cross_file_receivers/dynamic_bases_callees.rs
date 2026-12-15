impl HeritageResolver<'_, '_> {
    fn resolve_callees(
        &self,
        file: &std::path::Path,
        expression: &crate::codebase::dependencies::extract::ValueExpression,
        depth: usize,
    ) -> Vec<(std::path::PathBuf, CallableId)> {
        use crate::codebase::dependencies::extract::ValueExpression;
        if depth >= MAX_HERITAGE_DEPTH {
            return Vec::new();
        }
        let Some(index) = self.indexes.file(self.facts, file) else {
            return Vec::new();
        };
        match expression {
            ValueExpression::Callable(id) => vec![(file.to_path_buf(), *id)],
            ValueExpression::Named { name, scope, offset, context } => {
                if let Some(id) = index.resolve_local_callable_id(*scope, name) {
                    return vec![(file.to_path_buf(), id)];
                }
                if let Some(binding) = scope
                    .and_then(|s| scoped_name(&index.values.bindings, s, name))
                    .filter(|b| binding_is_live(b, *offset, *context))
                {
                    return self.resolve_callees(file, &binding.value, depth + 1);
                }
                matches!(scope, None | Some(0))
                    .then(|| index.imported.get(name))
                    .flatten()
                    .map_or_else(Vec::new, |b| {
                        self.resolve_imported_callees(file, b, &b.imported, depth)
                    })
            }
            ValueExpression::Member(base, member) => {
                match lookup_member_target(&index, base, member) {
                    Some(MemberLookup::Namespace(b, exp)) => {
                        self.resolve_imported_callees(file, b, &exp, depth)
                    }
                    Some(MemberLookup::Field(field)) => self.resolve_callees(file, field, depth + 1),
                    None => Vec::new(),
                }
            }
            _ => Vec::new(),
        }
    }

    fn resolve_imported_callees(
        &self,
        file: &std::path::Path,
        binding: &IndexedImportedBinding,
        export_name: &str,
        depth: usize,
    ) -> Vec<(std::path::PathBuf, CallableId)> {
        match self.resolve_imported_export(file, binding, export_name) {
            Some(ExportedCallableResolution::Callable(target_file, _, Some(id))) => {
                vec![(target_file, id)]
            }
            Some(ExportedCallableResolution::Value(target_file, local)) => self.resolve_callees(
                &target_file,
                &crate::codebase::dependencies::extract::ValueExpression::Named {
                    name: local,
                    scope: Some(0),
                    offset: u32::MAX,
                    context: None,
                },
                depth + 1,
            ),
            _ => Vec::new(),
        }
    }

    fn resolve_imported_export(
        &self,
        file: &std::path::Path,
        binding: &IndexedImportedBinding,
        export_name: &str,
    ) -> Option<ExportedCallableResolution> {
        let target = resolve_indexed_import(self.resolver, file, binding).and_then(|path| {
            self.edge_inputs
                .graph_files
                .visible_path(&path)
                .map(std::path::Path::to_path_buf)
        })?;
        let mut trace = ExportResolutionTrace::default();
        Some(resolve_exported_callable(
            self.edge_inputs,
            self.facts,
            self.resolver,
            &target,
            export_name,
            self.indexes,
            &mut trace,
        ))
    }
}

fn lookup_member_target<'a>(
    index: &'a CallableFileIndex,
    mut base: &'a crate::codebase::dependencies::extract::ValueExpression,
    member: &'a str,
) -> Option<MemberLookup<'a>> {
    use crate::codebase::dependencies::extract::{ImportedBindingKind, ValueExpression};
    let mut segments = vec![member];
    while let ValueExpression::Member(inner, prop) = base {
        segments.push(prop.as_str());
        base = inner;
    }
    segments.reverse();
    let ValueExpression::Named { name, scope, offset, context } = base else {
        return None;
    };
    if matches!(scope, None | Some(0)) {
        if let Some(b) = index
            .imported
            .get(name)
            .filter(|b| b.kind == ImportedBindingKind::Namespace)
        {
            return Some(MemberLookup::Namespace(b, segments.join(".")));
        }
    }
    let binding = scoped_name(&index.values.bindings, (*scope)?, name)?;
    if !binding_is_live(binding, *offset, *context) {
        return None;
    }
    let mut value = &binding.value;
    for &segment in &segments {
        let ValueExpression::Object(fields, _) = value else {
            return None;
        };
        value = fields.get(segment)?;
    }
    Some(MemberLookup::Field(value))
}
