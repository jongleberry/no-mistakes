impl RecursionCollector {
    fn visit_guarded_expr(&mut self, test: &Expression<'_>, negated: bool, arm: &Expression<'_>) {
        let saved = self.guards.len();
        if let Some(owner) = &self.owner {
            extract_guards_from_expr(
                test,
                &owner.params,
                &owner.reassigned,
                negated,
                &mut self.guards,
            );
        }
        self.visit_expression(arm);
        self.guards.truncate(saved);
    }
}

impl ParamGuard {
    fn unknown() -> Self {
        Self {
            param_index: 0,
            prop: None,
            kind: ParamGuardKind::Unknown,
        }
    }
}
