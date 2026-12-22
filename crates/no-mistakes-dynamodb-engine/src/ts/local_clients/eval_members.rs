impl EvalCtx<'_> {
    fn eval_member(
        &self,
        object: &Expression<'_>,
        key: Option<&str>,
        optional: bool,
    ) -> ClientSlot {
        match unwrap_keep_non_null(object) {
            Expression::Identifier(id) => match self.index.resolve_ref(id) {
                Some(ResolvedBinding::Object(resolved)) => {
                    eval_object_slot(resolved, key, optional)
                }
                Some(ResolvedBinding::UnprovenObject) => ClientSlot::unproven(),
                _ => ClientSlot::unrelated(),
            },
            Expression::ObjectExpression(lit) => self.eval_inline_object(lit, key, optional),
            _ => ClientSlot::unrelated(),
        }
    }

    fn eval_inline_object(
        &self,
        lit: &ObjectExpression<'_>,
        key: Option<&str>,
        opt: bool,
    ) -> ClientSlot {
        let Some(k) = key else {
            return ClientSlot::unrelated();
        };
        let mut matched = ClientSlot::unrelated();
        for prop in &lit.properties {
            match prop {
                ObjectPropertyKind::ObjectProperty(p)
                    if prop_key_name(&p.key).as_deref() == Some(k) =>
                {
                    matched = self.eval(&p.value);
                }
                ObjectPropertyKind::SpreadProperty(_) => matched = ClientSlot::unrelated(),
                _ => {}
            }
        }
        matched.downgrade_optional(opt)
    }
}
