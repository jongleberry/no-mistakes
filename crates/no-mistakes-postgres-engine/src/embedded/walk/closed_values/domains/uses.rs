use super::{
    find, unwrap_ts_wrappers, BindingPattern, Expression, ForOfStatement, ForStatementLeft,
    FxHashMap, FxHashSet, IdentifierReference, Statement, TSTypeQuery, TemplateLiteral,
};
use finish::Element;
use oxc_ast::ast::{BinaryExpression, BinaryOperator};
use oxc_ast_visit::{walk, Visit};
mod arguments;
mod callbacks;
mod copies;
mod finds;
mod finish;
mod reads;
mod shadows;
pub(super) use finds::destructured_row;
// Unknown uses can mutate the array through aliases, even after a function's
// declaration. Admit only the exact reads modeled by this analysis.
#[derive(Default)]
pub(super) struct Uses {
    pub(super) strings: FxHashSet<String>,
    shadows: shadows::Shadows,
    locals: Vec<(String, u32, u32, u32)>,
    /// `const copy = list.filter(..)`, checked like `locals`.
    copies: Vec<(String, u32, u32, u32)>,
    callbacks: callbacks::Callbacks,
    arguments: arguments::Arguments,
    pub(super) safe: FxHashSet<u32>,
    elements: Vec<Element>,
    pub(super) references: FxHashMap<String, std::collections::BTreeSet<u32>>,
    tagged_reads: FxHashMap<u32, Option<String>>,
    field_reads: FxHashSet<u32>,
    pub(super) unsafe_names: FxHashSet<String>,
    pub(super) guards: FxHashMap<u32, std::ops::Range<u32>>,
}
impl<'a> Visit<'a> for Uses {
    fn enter_node(&mut self, kind: oxc_ast::AstKind<'a>) {
        self.arguments.enter(kind);
        self.shadows.enter(kind);
        self.callbacks.enter(kind);
    }
    // Strict comparisons read their operands without passing them to user code.
    fn visit_binary_expression(&mut self, expression: &BinaryExpression<'a>) {
        if matches!(
            expression.operator,
            BinaryOperator::StrictEquality | BinaryOperator::StrictInequality
        ) {
            for operand in [&expression.left, &expression.right] {
                self.allow_guard(operand);
            }
        }
        walk::walk_binary_expression(self, expression);
    }
    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        if !self.safe.contains(&id.span.start) {
            if !self.shadows.contains(id) {
                self.unsafe_names.insert(id.name.to_string());
            }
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
            for (name, field) in decl
                .declarations
                .first()
                .map_or_else(Vec::new, |d| super::destructure::binding_fields(&d.id))
            {
                self.elements.push(Element {
                    name: name.to_string(),
                    start: s.span.start,
                    end: s.span.end,
                    array: xs.name.to_string(),
                    field,
                });
            }
        }
        walk::walk_for_of_statement(self, s);
    }
    fn visit_switch_statement(&mut self, s: &oxc_ast::ast::SwitchStatement<'a>) {
        self.allow_guard(&s.discriminant);
        walk::walk_switch_statement(self, s);
    }
    fn visit_tagged_template_expression(&mut self, t: &oxc_ast::ast::TaggedTemplateExpression<'a>) {
        // Tags receive raw values; allow only direct primitive field reads in finish().
        self.visit_expression(&t.tag);
        for expr in &t.quasi.expressions {
            match unwrap_ts_wrappers(expr) {
                Expression::StaticMemberExpression(m) => {
                    if let Expression::Identifier(id) = unwrap_ts_wrappers(&m.object) {
                        self.tagged_reads
                            .insert(id.span.start, Some(m.property.name.to_string()));
                    }
                }
                Expression::Identifier(id) => {
                    self.tagged_reads.insert(id.span.start, None);
                }
                _ => {}
            }
        }
        walk::walk_template_literal(self, &t.quasi);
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
    fn visit_call_expression(&mut self, call: &oxc_ast::ast::CallExpression<'a>) {
        self.safe.extend(super::derived::join_root_start(call));
        self.note_list_call(call);
        walk::walk_call_expression(self, call);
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
                        if decl.kind.is_const() {
                            self.indexed_choice(d.init.as_ref(), id, stmts);
                            self.note_copy(d.init.as_ref(), id, stmts);
                        }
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
            if let Some((start, check, range)) = find::guard(&pair[0], &pair[1]) {
                self.guards.insert(start, range);
                self.note_indexed_row(&pair[0], check, stmts);
                if let Statement::VariableDeclaration(decl) = &pair[0] {
                    let d = &decl.declarations[0];
                    if let (
                        BindingPattern::BindingIdentifier(id),
                        Some(Expression::CallExpression(c)),
                    ) = (&d.id, d.init.as_ref().map(unwrap_ts_wrappers))
                    {
                        if let Some(((receiver, parameter), xs, _, _)) =
                            find::shape(c, |_| None, |_, keys| Some(keys.into()))
                        {
                            self.safe.insert(receiver);
                            self.safe.insert(parameter);
                            self.field_reads.insert(check);
                            self.elements.push(Element {
                                name: id.name.to_string(),
                                start: stmts[0].span().start,
                                end: stmts[stmts.len() - 1].span().end,
                                array: xs.to_string(),
                                field: None,
                            });
                        }
                    }
                }
            }
        }
        self.destructured_finds(stmts, found);
        walk::walk_statements(self, stmts);
    }
}
