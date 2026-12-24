//! A `.join()` call the module's closed values make a constant string.
use super::{derived, CallExpression, ScopeVisitor};
use no_mistakes_ts_facts::derived_arrays::Val;

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn closed_join(
        &self,
        call: &CallExpression<'_>,
    ) -> Option<String> {
        if let Some(text) = self.domains().joined_call(call) {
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
            functions: None,
        };
        derived::join_text(call, &domains.values, env, self.source, &|name| {
            !domains.reassigned.is_module_binding(name, call_start)
                || (in_function && domains.exported.contains(name))
        })
    }
    /// Closed lists of strings a helper of this module can name. Another module
    /// can change an exported list before the helper runs.
    pub(in crate::embedded::walk) fn closed_lists(
        &self,
    ) -> crate::embedded::helpers::program::Lists {
        let domains = self.domains();
        domains
            .values
            .iter()
            .filter(|(name, values)| !domains.exported.contains(*name) && values.len() <= 64)
            .filter_map(|(name, values)| {
                let texts = values.iter().map(|value| match value {
                    Val::Str(text) => Some(text.clone()),
                    _ => None,
                });
                Some((name.clone(), texts.collect::<Option<Vec<_>>>()?))
            })
            .collect()
    }
}
