use super::{
    syntax, BindingPattern, Expression, IdentifierReference, ImportCollector,
    VariableDeclarationKind, VariableDeclarator,
};

// Only the literal shape is known during predeclaration. Member and alias
// validation needs the value-flow facts available later in source order.
pub(super) fn candidate<'a, 'b>(
    declaration: &'a VariableDeclarator<'b>,
) -> Option<(&'a str, &'a Expression<'b>)> {
    let BindingPattern::BindingIdentifier(binding) = &declaration.id else {
        return None;
    };
    let literal = syntax::const_literal(declaration.init.as_ref()?)?;
    if !matches!(literal, Expression::ObjectExpression(_))
        && !matches!(
            syntax::const_literal(literal).unwrap_or(literal),
            Expression::ArrayExpression(_)
        )
    {
        return None;
    }
    Some((binding.name.as_str(), literal))
}

impl ImportCollector {
    pub(in super::super::super) fn predeclare_runner_candidate(
        &mut self,
        declaration: &VariableDeclarator<'_>,
        kind: VariableDeclarationKind,
    ) {
        if !self.collect_call_eligibility
            || !self.collect_value_flow
            || kind != VariableDeclarationKind::Const
        {
            return;
        }
        if let Some((name, _)) = candidate(declaration) {
            self.receiver_escapes
                .runner_tables
                .candidates
                .insert(name.to_owned());
        }
    }

    pub(in super::super) fn record_runner_reference(
        &mut self,
        identifier: &IdentifierReference<'_>,
    ) {
        let name = identifier.name.as_str();
        let data = &self.receiver_escapes.runner_tables;
        if data.candidates.contains(name)
            && !data.allowed_reads.contains(&identifier.span.start)
            && self.callee_binding_scope(name) == Some(0)
        {
            let data = &mut self.receiver_escapes.runner_tables;
            if let Some(name) = data.candidates.take(name) {
                data.escaped.insert(name);
            }
        }
    }
}
