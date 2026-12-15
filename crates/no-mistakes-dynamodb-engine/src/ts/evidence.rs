use super::{const_scope::unwrap_call_start, literals::unwrap_ast};
use crate::control_flow_shared::Response;
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, BinaryOperator, BindingPattern, BlockStatement,
    Expression, ForOfStatement, ForStatement, FunctionBody, ObjectPropertyKind, Program,
    ReturnStatement, SimpleAssignmentTarget, StaticMemberExpression, UpdateOperator,
    VariableDeclarator, WhileStatement,
};
use oxc_ast_visit::{walk, Visit};
use rustc_hash::FxHashMap;

#[derive(Default)]
pub(super) struct Evidence {
    pub responses: FxHashMap<u32, Response>,
    bindings: FxHashMap<String, u32>,
    pub bounded: rustc_hash::FxHashSet<u32>,
}

impl Evidence {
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

fn request_items(expr: &Expression<'_>) -> Option<String> {
    let Expression::AwaitExpression(a) = unwrap_ast(expr) else {
        return None;
    };
    let Expression::CallExpression(c) = unwrap_ast(&a.argument) else {
        return None;
    };
    let Expression::NewExpression(n) = c.arguments.first()?.as_expression()? else {
        return None;
    };
    let Expression::ObjectExpression(obj) = n.arguments.first()?.as_expression()? else {
        return None;
    };
    obj.properties.iter().find_map(|prop| {
        let ObjectPropertyKind::ObjectProperty(p) = prop else {
            return None;
        };
        if p.key.static_name()?.as_str() != Some("RequestItems") {
            return None;
        }
        let Expression::Identifier(id) = unwrap_ast(&p.value) else {
            return None;
        };
        Some(id.name.to_string())
    })
}

impl<'a> Visit<'a> for Evidence {
    fn visit_function_body(&mut self, body: &FunctionBody<'a>) {
        let outer = std::mem::take(&mut self.bindings);
        walk::walk_function_body(self, body);
        self.bindings = outer;
    }
    fn visit_block_statement(&mut self, block: &BlockStatement<'a>) {
        let saved = self.bindings.clone();
        walk::walk_block_statement(self, block);
        self.bindings = saved;
    }
    fn visit_variable_declarator(&mut self, d: &VariableDeclarator<'a>) {
        walk::walk_variable_declarator(self, d);
        let BindingPattern::BindingIdentifier(id) = &d.id else {
            return;
        };
        self.bindings.remove(id.name.as_str());
        if let Some(expr) = &d.init {
            if let Some(start) = unwrap_call_start(expr) {
                self.bindings.insert(id.name.to_string(), start);
                self.responses.entry(start).or_default().request = request_items(expr);
            }
        }
    }
    fn visit_static_member_expression(&mut self, m: &StaticMemberExpression<'a>) {
        if let Some(r) = self.response(&m.object) {
            match m.property.name.as_str() {
                "Items" => r.items = true,
                "LastEvaluatedKey" => r.token = true,
                "UnprocessedItems" | "UnprocessedKeys" => r.unprocessed = true,
                _ => {}
            }
        }
        walk::walk_static_member_expression(self, m);
    }
    fn visit_assignment_expression(&mut self, a: &AssignmentExpression<'a>) {
        if let (
            AssignmentTarget::AssignmentTargetIdentifier(id),
            Expression::StaticMemberExpression(m),
        ) = (&a.left, unwrap_ast(&a.right))
        {
            if matches!(
                m.property.name.as_str(),
                "UnprocessedItems" | "UnprocessedKeys"
            ) {
                if let Some(r) = self.response(&m.object) {
                    r.subset = r.request.as_deref() == Some(id.name.as_str());
                }
            }
        }
        walk::walk_assignment_expression(self, a);
    }
    fn visit_return_statement(&mut self, s: &ReturnStatement<'a>) {
        if let Some(r) = s.argument.as_ref().and_then(|e| self.response(e)) {
            r.returned = true
        }
        if let Some(Expression::ObjectExpression(obj)) = &s.argument {
            for prop in &obj.properties {
                if let ObjectPropertyKind::ObjectProperty(p) = prop {
                    if let Some(r) = self.response(&p.value) {
                        r.returned = true;
                    }
                }
            }
        }
        walk::walk_return_statement(self, s);
    }
    fn visit_while_statement(&mut self, s: &WhileStatement<'a>) {
        if super::bounds::has_counter_break(&s.body) {
            self.bounded.insert(s.span.start);
        }
        walk::walk_while_statement(self, s);
    }
    fn visit_for_of_statement(&mut self, s: &ForOfStatement<'a>) {
        if super::bounds::has_counter_break(&s.body) {
            self.bounded.insert(s.span.start);
        }
        walk::walk_for_of_statement(self, s);
    }
    fn visit_for_statement(&mut self, s: &ForStatement<'a>) {
        if let (
            Some(Expression::BinaryExpression(test)),
            Some(Expression::UpdateExpression(update)),
        ) = (&s.test, &s.update)
        {
            if let (
                Expression::Identifier(counter),
                SimpleAssignmentTarget::AssignmentTargetIdentifier(id),
            ) = (&test.left, &update.argument)
            {
                if counter.name == id.name
                    && matches!(
                        test.operator,
                        BinaryOperator::LessThan | BinaryOperator::LessEqualThan
                    )
                    && update.operator == UpdateOperator::Increment
                    && matches!(
                        test.right,
                        Expression::NumericLiteral(_) | Expression::Identifier(_)
                    )
                {
                    self.bounded.insert(s.span.start);
                }
            }
        }
        walk::walk_for_statement(self, s);
    }
}
