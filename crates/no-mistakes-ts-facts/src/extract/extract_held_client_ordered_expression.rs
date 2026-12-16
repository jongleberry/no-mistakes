impl Flow<'_> {
    pub(in crate::extract) fn ordered_expression<'a>(
        &mut self,
        expr: &'a Expression<'a>,
        active: &mut Vec<Hold>,
        exits: &mut Exits,
    ) -> (&'a Expression<'a>, Option<Vec<Hold>>) {
        let expr = crate::syntax_helpers::unwrap_ts_wrappers(expr);
        if let Expression::SequenceExpression(seq) = expr {
            // Each operand sees the state left by its predecessors. Only
            // the final value flows into a declaration binding.
            let mut value = (expr, None);
            for item in &seq.expressions {
                value = self.ordered_expression(item, active, exits);
            }
            return value;
        }
        invalidate_expression_writes(&mut self.write_counts, active, expr);
        let release = release_expression(expr);
        let known_release = release.is_some_and(|(name, may_throw)| {
            !may_throw
                && active
                    .iter()
                    .any(|hold| hold.names.iter().any(|alias| alias == name))
        });
        if self.track_throws && expression_may_throw(expr) && !known_release {
            exits.add(Exit::Throw, active, expr.span().start);
        }
        let end = expr.span().end;
        let released = self.apply_release_expression(active, expr);
        self.cover_until(active, end);
        let captured = super::super::extract_held_client_destructure_writes::capture_operand_writes(
            active, expr,
        );
        if !released {
            self.apply_assignment(active, expr, end, captured.as_deref());
        }
        (expr, captured)
    }
}
