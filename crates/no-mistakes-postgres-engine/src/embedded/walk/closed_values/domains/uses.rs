use super::{
    find, unwrap_ts_wrappers, ArrayExpression, ArrayExpressionElement, BindingPattern,
    CallExpression, Expression, ForOfStatement, ForStatementLeft, FxHashMap, FxHashSet,
    IdentifierReference, Statement, TSTypeQuery, TemplateLiteral,
};
use oxc_ast_visit::{walk, Visit};
// Unknown uses can mutate the array through aliases, even after a function's
// declaration. Admit only the exact reads modeled by this analysis.
#[derive(Default)]
pub(super) struct Uses {
    safe: FxHashSet<u32>,
    pub(super) elements: Vec<(String, u32, u32, String)>,
    pub(super) references: FxHashMap<String, std::collections::BTreeSet<u32>>,
    field_reads: FxHashSet<u32>,
    pub(super) unsafe_names: FxHashSet<String>,
    pub(super) guards: FxHashMap<u32, u32>,
}
impl Uses {
    fn allow_field(&mut self, e: &Expression<'_>) {
        if let Expression::Identifier(id) = unwrap_ts_wrappers(e) {
            self.field_reads.insert(id.span.start);
        }
    }
    fn allow(&mut self, e: &Expression<'_>) {
        if let Expression::Identifier(id) = unwrap_ts_wrappers(e) {
            self.safe.insert(id.span.start);
        }
    }
}
impl<'a> Visit<'a> for Uses {
    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        if !self.safe.contains(&id.span.start) {
            self.unsafe_names.insert(id.name.to_string());
            if !self.field_reads.contains(&id.span.start) {
                self.references
                    .entry(id.name.to_string())
                    .or_default()
                    .insert(id.span.start);
            }
        }
    }
    fn visit_for_of_statement(&mut self, s: &ForOfStatement<'a>) {
        if let (ForStatementLeft::VariableDeclaration(decl), Expression::Identifier(xs)) =
            (&s.left, unwrap_ts_wrappers(&s.right))
        {
            if let Some(BindingPattern::BindingIdentifier(id)) =
                decl.declarations.first().map(|d| &d.id)
            {
                self.elements.push((
                    id.name.to_string(),
                    s.span.start,
                    s.span.end,
                    xs.name.to_string(),
                ));
            }
        }
        self.allow(&s.right);
        walk::walk_for_of_statement(self, s);
    }
    fn visit_template_literal(&mut self, t: &TemplateLiteral<'a>) {
        for expr in &t.expressions {
            let expr = match unwrap_ts_wrappers(expr) {
                Expression::ConditionalExpression(c) => match unwrap_ts_wrappers(&c.test) {
                    Expression::BinaryExpression(b) => &b.left,
                    _ => continue,
                },
                expr => expr,
            };
            if let Expression::StaticMemberExpression(m) = unwrap_ts_wrappers(expr) {
                self.allow_field(&m.object);
            }
            self.allow_field(expr);
        }
        walk::walk_template_literal(self, t);
    }
    fn visit_array_expression(&mut self, a: &ArrayExpression<'a>) {
        for item in &a.elements {
            if let ArrayExpressionElement::SpreadElement(s) = item {
                self.allow(&s.argument)
            }
        }
        walk::walk_array_expression(self, a);
    }
    fn visit_ts_type_query(&mut self, _: &TSTypeQuery<'a>) {}
    fn visit_call_expression(&mut self, c: &CallExpression<'a>) {
        if let Some((receiver, _, _)) = find::shape(c) {
            self.safe.insert(receiver);
        }
        walk::walk_call_expression(self, c);
    }
    fn visit_statements(&mut self, stmts: &oxc_allocator::Vec<'a, Statement<'a>>) {
        use oxc_span::GetSpan;
        for pair in stmts.windows(2) {
            if let Some((start, end)) = find::guard(&pair[0], &pair[1]) {
                self.guards.insert(start, end);
                if let Statement::VariableDeclaration(decl) = &pair[0] {
                    let d = &decl.declarations[0];
                    if let (
                        BindingPattern::BindingIdentifier(id),
                        Some(Expression::CallExpression(c)),
                    ) = (&d.id, d.init.as_ref().map(unwrap_ts_wrappers))
                    {
                        if let Some((_, xs, _)) = find::shape(c) {
                            self.elements.push((
                                id.name.to_string(),
                                end,
                                stmts[stmts.len() - 1].span().end,
                                xs.to_string(),
                            ));
                        }
                    }
                }
            }
        }
        walk::walk_statements(self, stmts);
    }
}
