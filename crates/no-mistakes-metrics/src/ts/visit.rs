//! `oxc_ast_visit::Visit` implementation for TS/JS complexity counting.

use super::naming::{is_anonymous_callable, property_key_name};
use super::TsComplexityCollector;
use oxc_ast::ast::{
    ArrowFunctionExpression, AssignmentExpression, AssignmentOperator, BindingPattern,
    CallExpression, CatchClause, Class, ComputedMemberExpression, ConditionalExpression,
    DoWhileStatement, ForInStatement, ForOfStatement, ForStatement, Function, IfStatement,
    LogicalExpression, MethodDefinition, ObjectProperty, PropertyDefinition,
    StaticMemberExpression, SwitchCase, VariableDeclarator, WhileStatement,
};
use oxc_ast_visit::{walk, Visit};

impl<'a> Visit<'a> for TsComplexityCollector<'_> {
    fn visit_class(&mut self, it: &Class<'a>) {
        let name = it.id.as_ref().map(|id| id.name.as_str().to_string());
        self.class_stack.push(name);
        walk::walk_class(self, it);
        self.class_stack.pop();
    }

    fn visit_variable_declarator(&mut self, it: &VariableDeclarator<'a>) {
        walk::walk_binding_pattern(self, &it.id);
        if let Some(init) = it.init.as_ref() {
            if let BindingPattern::BindingIdentifier(id) = &it.id {
                if is_anonymous_callable(init) {
                    self.pending_name = Some(id.name.as_str().to_string());
                }
            }
            walk::walk_expression(self, init);
            self.pending_name = None;
        }
    }

    fn visit_object_property(&mut self, it: &ObjectProperty<'a>) {
        walk::walk_property_key(self, &it.key);
        if is_anonymous_callable(&it.value) {
            self.pending_name = property_key_name(&it.key, self.source);
        }
        walk::walk_expression(self, &it.value);
        self.pending_name = None;
    }

    fn visit_property_definition(&mut self, it: &PropertyDefinition<'a>) {
        walk::walk_property_key(self, &it.key);
        if let Some(value) = it.value.as_ref() {
            if is_anonymous_callable(value) {
                self.pending_name =
                    property_key_name(&it.key, self.source).map(|n| self.qualify_with_class(n));
            }
            walk::walk_expression(self, value);
            self.pending_name = None;
        }
    }

    fn visit_method_definition(&mut self, it: &MethodDefinition<'a>) {
        let Some(body) = it.value.body.as_ref() else {
            return;
        };
        let raw_name =
            property_key_name(&it.key, self.source).unwrap_or_else(|| "method".to_string());
        let name = self.qualify_with_class(raw_name);
        self.enter(name, it.span.start, it.span.end);
        walk::walk_formal_parameters(self, &it.value.params);
        walk::walk_function_body(self, body);
        self.exit();
    }

    fn visit_function(&mut self, it: &Function<'a>, _flags: oxc_syntax::scope::ScopeFlags) {
        let Some(body) = it.body.as_ref() else {
            return;
        };
        let inherited = self.pending_name.take();
        let name = it
            .id
            .as_ref()
            .map(|id| id.name.as_str().to_string())
            .or(inherited)
            .unwrap_or_else(|| format!("anon@{}", self.lines.line_of(it.span.start)));
        self.enter(name, it.span.start, it.span.end);
        walk::walk_formal_parameters(self, &it.params);
        walk::walk_function_body(self, body);
        self.exit();
    }

    fn visit_arrow_function_expression(&mut self, it: &ArrowFunctionExpression<'a>) {
        let name = self
            .pending_name
            .take()
            .unwrap_or_else(|| format!("arrow@{}", self.lines.line_of(it.span.start)));
        self.enter(name, it.span.start, it.span.end);
        walk::walk_arrow_function_expression(self, it);
        self.exit();
    }

    fn visit_if_statement(&mut self, it: &IfStatement<'a>) {
        self.bump();
        walk::walk_if_statement(self, it);
    }

    fn visit_conditional_expression(&mut self, it: &ConditionalExpression<'a>) {
        self.bump();
        walk::walk_conditional_expression(self, it);
    }

    fn visit_logical_expression(&mut self, it: &LogicalExpression<'a>) {
        self.bump();
        walk::walk_logical_expression(self, it);
    }

    fn visit_assignment_expression(&mut self, it: &AssignmentExpression<'a>) {
        if matches!(
            it.operator,
            AssignmentOperator::LogicalAnd
                | AssignmentOperator::LogicalOr
                | AssignmentOperator::LogicalNullish
        ) {
            self.bump();
        }
        walk::walk_assignment_expression(self, it);
    }

    fn visit_switch_case(&mut self, it: &SwitchCase<'a>) {
        if it.test.is_some() {
            self.bump();
        }
        walk::walk_switch_case(self, it);
    }

    fn visit_for_statement(&mut self, it: &ForStatement<'a>) {
        self.bump();
        walk::walk_for_statement(self, it);
    }

    fn visit_for_in_statement(&mut self, it: &ForInStatement<'a>) {
        self.bump();
        walk::walk_for_in_statement(self, it);
    }

    fn visit_for_of_statement(&mut self, it: &ForOfStatement<'a>) {
        self.bump();
        walk::walk_for_of_statement(self, it);
    }

    fn visit_while_statement(&mut self, it: &WhileStatement<'a>) {
        self.bump();
        walk::walk_while_statement(self, it);
    }

    fn visit_do_while_statement(&mut self, it: &DoWhileStatement<'a>) {
        self.bump();
        walk::walk_do_while_statement(self, it);
    }

    fn visit_catch_clause(&mut self, it: &CatchClause<'a>) {
        self.bump();
        walk::walk_catch_clause(self, it);
    }

    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        if self.options.count_optional_chaining && it.optional {
            self.bump();
        }
        walk::walk_call_expression(self, it);
    }

    fn visit_static_member_expression(&mut self, it: &StaticMemberExpression<'a>) {
        if self.options.count_optional_chaining && it.optional {
            self.bump();
        }
        walk::walk_static_member_expression(self, it);
    }

    fn visit_computed_member_expression(&mut self, it: &ComputedMemberExpression<'a>) {
        if self.options.count_optional_chaining && it.optional {
            self.bump();
        }
        walk::walk_computed_member_expression(self, it);
    }
}
