use super::{const_scope::unwrap_call_start, literals::unwrap_ast};
use crate::control_flow_shared::Response;
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, BindingPattern, BlockStatement, Expression,
    ForOfStatement, ForStatement, FunctionBody, ObjectPropertyKind, Program, ReturnStatement,
    StaticMemberExpression, VariableDeclarator, WhileStatement,
};
use oxc_ast_visit::{walk, Visit};
mod response;
use rustc_hash::FxHashMap;

#[derive(Default)]
pub(super) struct Evidence {
    pub responses: FxHashMap<u32, Response>,
    in_loop: bool,
    labels: FxHashMap<u32, Vec<String>>,
    scopes: FxHashMap<String, u32>,
    subsets: FxHashMap<String, u32>,
    bindings: FxHashMap<String, u32>,
    pub bounded: rustc_hash::FxHashSet<u32>,
}

impl Evidence {
    fn subset_source(&self, a: &AssignmentExpression<'_>, name: &str) -> Option<u32> {
        let Expression::StaticMemberExpression(m) = unwrap_ast(&a.right) else {
            return None;
        };
        if a.operator != oxc_ast::ast::AssignmentOperator::Assign
            || !matches!(
                m.property.name.as_str(),
                "UnprocessedItems" | "UnprocessedKeys"
            )
        {
            return None;
        }
        let Expression::Identifier(source) = unwrap_ast(&m.object) else {
            return None;
        };
        let start = *self.bindings.get(source.name.as_str())?;
        let (queue, scope) = self.responses.get(&start)?.request.as_ref()?;
        (queue == name && *scope == self.scopes.get(name).copied()).then_some(start)
    }

    pub fn collect(program: &Program<'_>) -> Self {
        let mut facts = Self::default();
        facts.visit_program(program);
        facts
    }

    fn response(&mut self, expr: &Expression<'_>) -> Option<&mut Response> {
        let Expression::Identifier(id) = unwrap_ast(expr) else {
            return None;
        };
        self.responses.get_mut(self.bindings.get(id.name.as_str())?)
    }
}

impl<'a> Visit<'a> for Evidence {
    fn visit_statement(&mut self, stmt: &oxc_ast::ast::Statement<'a>) {
        if let oxc_ast::ast::Statement::LabeledStatement(label) = stmt {
            super::bounds::record_label(&mut self.labels, label);
        }
        let outermost = !self.in_loop && stmt.is_iteration_statement();
        self.in_loop |= outermost;
        walk::walk_statement(self, stmt);
        // An outer iteration can re-enter a completed inner retry loop.
        if outermost {
            self.in_loop = false;
            self.subsets.clear();
        }
    }
    fn visit_function_body(&mut self, body: &FunctionBody<'a>) {
        let in_loop = std::mem::take(&mut self.in_loop);
        let subsets = std::mem::take(&mut self.subsets);
        let outer = std::mem::take(&mut self.bindings);
        walk::walk_function_body(self, body);
        self.bindings = outer;
        self.subsets = subsets;
        self.in_loop = in_loop;
    }
    fn visit_block_statement(&mut self, block: &BlockStatement<'a>) {
        let saved = self.bindings.clone();
        let scopes = self.scopes.clone();
        let shadowed = response::enter_block(block, &mut self.subsets, &mut self.scopes);
        walk::walk_block_statement(self, block);
        for (name, prior) in shadowed {
            self.subsets.remove(&name);
            if let Some(start) = prior {
                self.subsets.insert(name, start);
            }
        }
        self.scopes = scopes;
        self.bindings = saved;
    }
    fn visit_variable_declarator(&mut self, d: &VariableDeclarator<'a>) {
        walk::walk_variable_declarator(self, d);
        if let (BindingPattern::ObjectPattern(pattern), Some(expr)) = (&d.id, &d.init) {
            if let Some(r) = self.response(expr) {
                for prop in &pattern.properties {
                    if let Some(key) = prop.key.static_name().as_ref().and_then(|key| key.as_str())
                    {
                        response::mark_read(r, key);
                    }
                }
            }
        }
        let BindingPattern::BindingIdentifier(id) = &d.id else {
            return;
        };
        self.bindings.remove(id.name.as_str());
        if let Some(expr) = &d.init {
            if let Some(start) = unwrap_call_start(expr) {
                self.bindings.insert(id.name.to_string(), start);
                self.record_request(start, expr);
            }
        }
    }
    fn visit_static_member_expression(&mut self, m: &StaticMemberExpression<'a>) {
        if let Some(r) = self.response(&m.object) {
            response::mark_read(r, m.property.name.as_str());
        }
        walk::walk_static_member_expression(self, m);
    }
    fn visit_unary_expression(&mut self, expr: &oxc_ast::ast::UnaryExpression<'a>) {
        if expr.operator == oxc_ast::ast::UnaryOperator::Delete
            && expr
                .argument
                .get_member_expr()
                .is_some_and(|m| self.cursor_write(m))
        {
            return;
        }
        walk::walk_unary_expression(self, expr);
    }
    fn visit_assignment_expression(&mut self, a: &AssignmentExpression<'a>) {
        if a.left
            .as_member_expression()
            .is_some_and(|m| self.cursor_write(m))
        {
            self.visit_expression(&a.right);
            return;
        }
        // Reads on the right still refer to the previous response.
        walk::walk_assignment_expression(self, a);
        if let AssignmentTarget::AssignmentTargetIdentifier(id) = &a.left {
            let name = id.name.as_str();
            // An overwrite before the next iteration invalidates the retry subset.
            if let Some(start) = self.subsets.remove(name) {
                self.responses.entry(start).or_default().subset = false;
            }
            if let Some(start) = self.subset_source(a, name) {
                self.responses.entry(start).or_default().subset = true;
                self.subsets.insert(name.to_owned(), start);
            }
            if !response::preserves_cursor(a, name) {
                self.bindings.remove(name);
            }
        }
    }
    fn visit_return_statement(&mut self, s: &ReturnStatement<'a>) {
        if let Some(r) = s.argument.as_ref().and_then(|e| self.response(e)) {
            r.returned |= !r.cursor_removed
        }
        if let Some(Expression::ObjectExpression(obj)) = &s.argument {
            for prop in &obj.properties {
                if let ObjectPropertyKind::ObjectProperty(p) = prop {
                    if let Some(r) = self.response(&p.value) {
                        r.returned |= !r.cursor_removed;
                    }
                }
            }
        }
        walk::walk_return_statement(self, s);
    }
    fn visit_while_statement(&mut self, s: &WhileStatement<'a>) {
        if super::bounds::has_counter_break(
            &s.body,
            self.labels.remove(&s.span.start).unwrap_or_default(),
        ) {
            self.bounded.insert(s.span.start);
        }
        walk::walk_while_statement(self, s);
    }
    fn visit_for_of_statement(&mut self, s: &ForOfStatement<'a>) {
        if super::bounds::has_counter_break(
            &s.body,
            self.labels.remove(&s.span.start).unwrap_or_default(),
        ) {
            self.bounded.insert(s.span.start);
        }
        walk::walk_for_of_statement(self, s);
    }
    fn visit_for_statement(&mut self, s: &ForStatement<'a>) {
        if super::bounds::counted_for(s) {
            self.bounded.insert(s.span.start);
        }
        walk::walk_for_statement(self, s);
    }
}
