//! A `.join()` call the module's closed values make a constant string.
use super::{derived, CallExpression, ScopeVisitor};

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn closed_join(
        &self,
        call: &CallExpression<'_>,
    ) -> Option<String> {
        if let Some(text) = self.domains().loop_join(call) {
            return Some(text.clone());
        }
        let domains = self.domains();
        let in_function = !self.function_scopes.is_empty();
        let call_start = call.span.start;
        let env = derived::JoinEnv {
            strings: &domains.module_const_strings,
            objects: &domains.module_const_objects,
            object_shadowed: domains.object_global_shadowed
                || self.domain_scope("Object").is_some(),
        };
        derived::join_text(call, &domains.values, env, self.source, &|name| {
            !domains.reassigned.is_module_binding(name, call_start)
                || (in_function && domains.exported.contains(name))
        })
    }
}
