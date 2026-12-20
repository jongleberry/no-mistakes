impl ImportCollector {
    fn is_global_bun_member_alias(&self, target: &str) -> bool {
        self.call_target_identity(target) == CallTargetIdentity::Global
            && matches!(
                target
                    .strip_prefix("globalThis.")
                    .or_else(|| target.strip_prefix("global."))
                    .or_else(|| target.strip_prefix("self."))
                    .or_else(|| target.strip_prefix("window."))
                    .unwrap_or(target),
                "Bun.spawn" | "Bun.spawnSync" | "Bun.$"
            )
    }

    fn record_global_bun_destructured_aliases(
        &mut self,
        pattern: &oxc_ast::ast::ObjectPattern<'_>,
        init: &Expression<'_>,
        declared_at: u32,
    ) {
        let Some(base) = simple_callee_name(init) else {
            return;
        };
        if self.call_target_identity(&base) != CallTargetIdentity::Global
            || !matches!(
                base.as_str(),
                "Bun" | "globalThis.Bun" | "global.Bun" | "self.Bun" | "window.Bun"
            )
        {
            return;
        }
        for property in &pattern.properties {
            if property.key.is_computed() {
                continue;
            }
            let (Some(key), Some(local)) = (
                crate::syntax_helpers::static_property_key_name(&property.key),
                binding_identifier_name(&property.value),
            ) else {
                continue;
            };
            self.push_callable_alias(local.to_string(), format!("{base}.{key}"), declared_at);
        }
    }
}
