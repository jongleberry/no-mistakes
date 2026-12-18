use super::{
    find, unwrap_ts_wrappers, BindingPattern, Expression, ForOfStatement, ForStatementLeft,
    FxHashMap, FxHashSet, IdentifierReference, Statement, TSTypeQuery, TemplateLiteral,
};
use oxc_ast::ast::{BinaryExpression, BinaryOperator};
use oxc_ast_visit::{walk, Visit};
mod finds;
// Unknown uses can mutate the array through aliases, even after a function's
// declaration. Admit only the exact reads modeled by this analysis.
#[derive(Default)]
pub(super) struct Uses {
    pub(super) strings: FxHashSet<String>,
    locals: Vec<(String, u32, u32, u32)>,
    pub(super) safe: FxHashSet<u32>,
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
    /// Both operands of a strict equality are pure reads: neither a variable
    /// read nor a property read can mutate the rows, so a literal comparison
    /// guard is always a safe use.
    fn visit_binary_expression(&mut self, expression: &BinaryExpression<'a>) {
        if matches!(
            expression.operator,
            BinaryOperator::StrictEquality | BinaryOperator::StrictInequality
        ) {
            for operand in [&expression.left, &expression.right] {
                match unwrap_ts_wrappers(operand) {
                    Expression::StaticMemberExpression(member) if !member.optional => {
                        self.allow_field(&member.object)
                    }
                    Expression::Identifier(_) => self.allow_field(operand),
                    _ => {}
                }
            }
        }
        walk::walk_binary_expression(self, expression);
    }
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
        if let Expression::Identifier(xs) = unwrap_ts_wrappers(&s.right) {
            if self.strings.contains(xs.name.as_str()) {
                self.allow(&s.right);
                return walk::walk_for_of_statement(self, s);
            }
        }
        if let (ForStatementLeft::VariableDeclaration(decl), Expression::Identifier(xs)) =
            (&s.left, unwrap_ts_wrappers(&s.right))
        {
            if decl.kind.is_const() {
                self.allow(&s.right);
            }
            // A destructured element may hold an object, so each bound name
            // counts as the element: writing through it changes the array.
            for name in decl
                .declarations
                .first()
                .map_or_else(Vec::new, |d| super::binding_names(&d.id))
            {
                self.elements.push((
                    name.to_string(),
                    s.span.start,
                    s.span.end,
                    xs.name.to_string(),
                ));
            }
        }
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
    fn visit_ts_type_query(&mut self, _: &TSTypeQuery<'a>) {}
    fn visit_statements(&mut self, stmts: &oxc_allocator::Vec<'a, Statement<'a>>) {
        use oxc_span::GetSpan;
        for stmt in stmts {
            if let Statement::VariableDeclaration(decl) = stmt {
                for d in &decl.declarations {
                    if let Some(row) = destructured_row(d).filter(|_| decl.kind.is_const()) {
                        self.field_reads.insert(row.span.start);
                    }
                    if let BindingPattern::BindingIdentifier(id) = &d.id {
                        if d.type_annotation.is_some() {
                            self.locals.push((
                                id.name.to_string(),
                                id.span.start,
                                stmts[0].span().start,
                                stmts[stmts.len() - 1].span().end,
                            ));
                        }
                    }
                }
            }
        }
        let found = self.elements.len();
        for pair in stmts.windows(2) {
            if let Some((start, check, end)) = find::guard(&pair[0], &pair[1]) {
                self.guards.insert(start, end);
                if let Statement::VariableDeclaration(decl) = &pair[0] {
                    let d = &decl.declarations[0];
                    if let (
                        BindingPattern::BindingIdentifier(id),
                        Some(Expression::CallExpression(c)),
                    ) = (&d.id, d.init.as_ref().map(unwrap_ts_wrappers))
                    {
                        if let Some(((receiver, parameter), xs, _, _)) = find::shape(c, |_| None) {
                            self.safe.insert(receiver);
                            self.safe.insert(parameter);
                            self.field_reads.insert(check);
                            self.elements.push((
                                id.name.to_string(),
                                stmts[0].span().start,
                                stmts[stmts.len() - 1].span().end,
                                xs.to_string(),
                            ));
                        }
                    }
                }
            }
        }
        self.destructured_finds(stmts, found);
        walk::walk_statements(self, stmts);
    }
}
impl Uses {
    pub(super) fn finish(
        mut self,
        domains: &mut super::Domains,
        spreads: Vec<(String, String)>,
    ) -> FxHashSet<String> {
        for (name, start, end, array) in self.elements {
            if self
                .references
                .get(&name)
                .is_some_and(|refs| refs.range(start..end).next().is_some())
            {
                self.unsafe_names.insert(array);
            }
        }
        for (name, id, start, end) in self.locals {
            if !self
                .references
                .get(&name)
                .is_some_and(|refs| refs.range(start..end).next().is_some())
            {
                domains.stable_locals.insert(id);
            }
        }
        // Spreading copies references. A write through any copy invalidates
        // the shared rows in its sources, including transitive spreads.
        for (copy, source) in spreads.iter().rev() {
            if domains.exported.contains(copy) {
                domains.exported.insert(source.clone());
            }
            if self.unsafe_names.contains(copy) {
                self.unsafe_names.insert(source.clone());
            }
        }
        for (copy, source) in spreads {
            if domains.exported.contains(&source) {
                domains.exported.insert(copy);
            }
        }
        domains.guards = self.guards;
        self.unsafe_names
    }
}

// Exclude defaults, computed keys and rest patterns from plain field reads.
pub(super) fn destructured_row<'a>(
    d: &'a super::VariableDeclarator<'a>,
) -> Option<&'a IdentifierReference<'a>> {
    let BindingPattern::ObjectPattern(pattern) = &d.id else {
        return None;
    };
    if pattern.rest.is_some()
        || pattern.properties.iter().any(|p| {
            p.key.is_computed() || !matches!(p.value, BindingPattern::BindingIdentifier(_))
        })
    {
        return None;
    }
    match unwrap_ts_wrappers(d.init.as_ref()?) {
        Expression::Identifier(id) => Some(id),
        _ => None,
    }
}
