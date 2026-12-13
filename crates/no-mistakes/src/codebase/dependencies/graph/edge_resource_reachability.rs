#[derive(Clone, Copy, PartialEq, Eq)]
enum ExportedUnknownCall {
    None,
    Call,
    Construct,
}

/// Resource reachability for one file.
///
/// Exported factories and constructed classes stay out of `reachable` so
/// unresolved initializer calls (`' ready '.trim()`, `this['load']()`) cannot
/// unlock unconstructed sibling classes, while still keeping conservative
/// reachability for non-constructor helpers and dynamic `new` calls.
struct ResourceReachability<'a> {
    facts: &'a TsFileFacts,
    reachable: HashSet<crate::codebase::dependencies::extract::CallableId>,
    exported_reachable: HashSet<crate::codebase::dependencies::extract::CallableId>,
    exported_unknown: ExportedUnknownCall,
    unconstructed_class_ids: HashSet<crate::codebase::dependencies::extract::CallableId>,
    unconstructed_class_scopes: Vec<&'a str>,
    static_member_ids: HashSet<crate::codebase::dependencies::extract::CallableId>,
    static_member_scopes: Vec<&'a str>,
}

impl<'a> ResourceReachability<'a> {
    fn new(facts: &'a TsFileFacts) -> Self {
        let reachable = import_scopes(facts, ImportRoots::Dependency);
        let exported_reachable = import_scopes(facts, ImportRoots::Exported);
        let exported_unknown = exported_unknown_call_kind(facts, &exported_reachable);
        let (mut unconstructed_class_ids, mut unconstructed_class_scopes) =
            (HashSet::new(), Vec::new());
        let (mut static_member_ids, mut static_member_scopes) = (HashSet::new(), Vec::new());

        if exported_unknown == ExportedUnknownCall::Call && !facts.class_scopes.is_empty() {
            let mut constructed_names = HashSet::new();
            for (id, name) in &facts.callable_scope_ids {
                if !facts.class_scopes.contains(name) {
                    continue;
                }
                if exported_reachable.contains(id)
                    || reachable.contains(id)
                    || exported_function_scope(facts, Some(name), Some(*id))
                    || exported_resource_symbol_scope(facts, Some(name))
                {
                    constructed_names.insert(name.as_str());
                } else {
                    unconstructed_class_ids.insert(*id);
                }
            }
            for (id, name) in &facts.callable_scope_ids {
                if unconstructed_class_ids.contains(id)
                    && !constructed_names.contains(name.as_str())
                {
                    unconstructed_class_scopes.push(name.as_str());
                }
            }
            for &(_, _, member_id) in facts
                .class_member_callable_ids
                .iter()
                .chain(&facts.static_getter_callable_ids)
                .chain(&facts.static_setter_callable_ids)
            {
                static_member_ids.insert(member_id);
            }
            if !static_member_ids.is_empty() {
                for (id, name) in &facts.callable_scope_ids {
                    if static_member_ids.contains(id) {
                        static_member_scopes.push(name.as_str());
                    }
                }
            }
        }

        Self {
            facts,
            reachable,
            exported_reachable,
            exported_unknown,
            unconstructed_class_ids,
            unconstructed_class_scopes,
            static_member_ids,
            static_member_scopes,
        }
    }

    fn allows_call(&self, call: &ResourceCall) -> bool {
        self.allows_exported_scope(call.function_scope.as_deref(), call.function_scope_id)
            || resource_is_reachable(call, self.facts, &self.reachable)
    }

    fn allows_diagnostic(&self, diagnostic: &crate::codebase::ts_resources::ResourceDiagnostic) -> bool {
        self.allows_exported_scope(
            diagnostic.function_scope.as_deref(),
            diagnostic.function_scope_id,
        ) || resource_diagnostic_is_reachable(diagnostic, self.facts, &self.reachable)
    }

    fn allows_exported_scope(
        &self,
        scope: Option<&str>,
        scope_id: Option<crate::codebase::dependencies::extract::CallableId>,
    ) -> bool {
        let Some(id) = scope_id else {
            return true;
        };
        if self.exported_reachable.contains(&id) {
            return true;
        }
        match self.exported_unknown {
            ExportedUnknownCall::None => false,
            ExportedUnknownCall::Construct => true,
            ExportedUnknownCall::Call => !self.is_unconstructed_class_instance_scope(scope, id),
        }
    }

    fn is_unconstructed_class_instance_scope(
        &self,
        scope: Option<&str>,
        id: crate::codebase::dependencies::extract::CallableId,
    ) -> bool {
        if self.unconstructed_class_ids.contains(&id) {
            return true;
        }
        if self.static_member_ids.contains(&id) {
            return false;
        }
        scope.is_some_and(|scope| {
            !self
                .static_member_scopes
                .iter()
                .any(|member| scope_is_within(scope, member))
                && self
                    .unconstructed_class_scopes
                    .iter()
                    .any(|class_scope| scope == *class_scope || scope_is_within(scope, class_scope))
        })
    }
}

fn exported_unknown_call_kind(
    facts: &TsFileFacts,
    exported_reachable: &HashSet<crate::codebase::dependencies::extract::CallableId>,
) -> ExportedUnknownCall {
    use crate::codebase::dependencies::extract::InvocationKind;
    let mut kind = ExportedUnknownCall::None;
    for call in &facts.unknown_calls {
        if call
            .caller_id
            .is_some_and(|id| exported_reachable.contains(&id))
        {
            if call.invocation == InvocationKind::Construct {
                return ExportedUnknownCall::Construct;
            }
            kind = ExportedUnknownCall::Call;
        }
    }
    kind
}

fn scope_is_within(scope: &str, root: &str) -> bool {
    scope
        .strip_prefix(root)
        .is_some_and(|rest| rest.starts_with('/'))
}
