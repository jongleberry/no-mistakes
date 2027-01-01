use super::{ResourceDiagnostic, ResourceDiagnosticKind, ResourceVisitor};

impl ResourceVisitor<'_> {
    pub(super) fn finish_file_helpers(&mut self) {
        for (owner, helper) in &self.file_helpers {
            for (position, read) in &helper.reads {
                let mut unknown = helper.unknown || helper.arguments.is_empty();
                let mut paths = std::collections::BTreeSet::new();
                for args in &helper.arguments {
                    if let Some(Some(value)) = args.values.get(*position) {
                        paths.insert((value, &args.scope, args.id));
                    } else {
                        unknown = true;
                    }
                }
                for (argument, scope, id) in paths {
                    let mut call = read.clone();
                    // Reachability decides which caller supplied the path. Keep the
                    // read site for provenance and any nested closure's own scope.
                    if read.function_scope_id.map(|scope| scope.0) == Some(*owner) {
                        call.function_scope.clone_from(scope);
                        call.function_scope_id = id;
                    }
                    if call.path.base == super::ResourcePathBase::AnalysisRoot {
                        call.path.value.clone_from(argument);
                    } else {
                        call.path.value =
                            format!("{}/{}", read.path.value.trim_end_matches('/'), argument);
                    }
                    self.facts.calls.push(call);
                }
                if unknown {
                    self.facts.diagnostics.push(ResourceDiagnostic {
                        kind: ResourceDiagnosticKind::DynamicPath,
                        line: read.line,
                        function_scope: read.function_scope.clone(),
                        function_scope_id: read.function_scope_id,
                    });
                }
            }
        }
    }
}
