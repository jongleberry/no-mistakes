//! `oxc_ast_visit::Visit` implementation for TS/JS complexity counting.

use super::naming::property_key_name;
use super::TsComplexityCollector;
use oxc_ast::ast::{
    AccessorProperty, ArrowFunctionExpression, AssignmentExpression, AssignmentOperator,
    BindingPattern, CallExpression, CatchClause, Class, ComputedMemberExpression,
    ConditionalExpression, DoWhileStatement, ForInStatement, ForOfStatement, ForStatement,
    Function, IfStatement, LogicalExpression, MethodDefinition, ObjectMethodProperty,
    ObjectProperty, PrivateFieldExpression, PropertyDefinition, StaticMemberExpression, SwitchCase,
    TSNamespaceDeclaration, VariableDeclarator, WhileStatement,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::GetSpan;

impl<'a> Visit<'a> for TsComplexityCollector<'_> {
    fn visit_ts_namespace_declaration(&mut self, it: &TSNamespaceDeclaration<'a>) {
        self.scope_stack.push(it.id.name.as_str().to_string());
        walk::walk_ts_namespace_declaration(self, it);
        self.scope_stack.pop();
    }
    fn visit_class(&mut self, it: &Class<'a>) {
        let inherited = self.pending_name.take();
        let name = it
            .id
            .as_ref()
            .map(|id| id.name.as_str().to_string())
            .or(inherited)
            .unwrap_or_else(|| self.next_anonymous_name("class"));
        self.scope_stack.push(name);
        walk::walk_class(self, it);
        self.scope_stack.pop();
    }

    fn visit_variable_declarator(&mut self, it: &VariableDeclarator<'a>) {
        walk::walk_binding_pattern(self, &it.id);
        let Some(init) = it.init.as_ref() else {
            return;
        };
        let name = match &it.id {
            BindingPattern::BindingIdentifier(id) => Some(id.name.as_str().to_string()),
            _ => None,
        };
        self.walk_named_expression(name, init);
    }

    fn visit_object_property(&mut self, it: &ObjectProperty<'a>) {
        walk::walk_property_key(self, &it.key);
        let key_name = property_key_name(&it.key, self.source);
        self.walk_named_expression(key_name, &it.value);
    }

    fn visit_object_method_property(&mut self, it: &ObjectMethodProperty<'a>) {
        if it.key.is_computed() {
            walk::walk_property_key(self, &it.key);
        }
        let Some(body) = it.value.body.as_ref() else {
            return;
        };
        let local = property_key_name(&it.key, self.source).unwrap_or_else(|| "method".to_string());
        self.enter_scoped(local, it.value.span.start, it.value.span.end, |this| {
            walk::walk_formal_parameters(this, &it.value.params);
            walk::walk_function_body(this, body);
        });
    }

    fn visit_property_definition(&mut self, it: &PropertyDefinition<'a>) {
        self.walk_class_field(&it.decorators, &it.key, it.value.as_ref(), it.r#static);
    }

    fn visit_accessor_property(&mut self, it: &AccessorProperty<'a>) {
        self.walk_class_field(&it.decorators, &it.key, it.value.as_ref(), it.r#static);
    }

    fn visit_method_definition(&mut self, it: &MethodDefinition<'a>) {
        walk::walk_decorators(self, &it.decorators);
        if it.key.is_computed() {
            walk::walk_property_key(self, &it.key);
        }
        let Some(body) = it.value.body.as_ref() else {
            return;
        };
        let local = property_key_name(&it.key, self.source).unwrap_or_else(|| "method".to_string());
        let start = if it.decorators.is_empty() {
            it.span.start
        } else {
            it.key.span().start
        };
        self.enter_scoped(local, start, it.span.end, |this| {
            walk::walk_formal_parameters(this, &it.value.params);
            walk::walk_function_body(this, body);
        });
    }

    fn visit_function(&mut self, it: &Function<'a>, _flags: oxc_syntax::scope::ScopeFlags) {
        let Some(body) = it.body.as_ref() else {
            return;
        };
        let inherited = self.pending_name.take();
        let local = it
            .id
            .as_ref()
            .map(|id| id.name.as_str().to_string())
            .or(inherited)
            .unwrap_or_else(|| self.next_anonymous_name("anon"));
        self.enter_scoped(local, it.span.start, it.span.end, |this| {
            walk::walk_formal_parameters(this, &it.params);
            walk::walk_function_body(this, body);
        });
    }

    fn visit_arrow_function_expression(&mut self, it: &ArrowFunctionExpression<'a>) {
        let local = self
            .pending_name
            .take()
            .unwrap_or_else(|| self.next_anonymous_name("arrow"));
        self.enter_scoped(local, it.span.start, it.span.end, |this| {
            walk::walk_arrow_function_expression(this, it);
        });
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
        self.bump_if_optional(it.optional);
        walk::walk_call_expression(self, it);
    }

    fn visit_static_member_expression(&mut self, it: &StaticMemberExpression<'a>) {
        self.bump_if_optional(it.optional);
        walk::walk_static_member_expression(self, it);
    }

    fn visit_computed_member_expression(&mut self, it: &ComputedMemberExpression<'a>) {
        self.bump_if_optional(it.optional);
        walk::walk_computed_member_expression(self, it);
    }

    fn visit_private_field_expression(&mut self, it: &PrivateFieldExpression<'a>) {
        self.bump_if_optional(it.optional);
        walk::walk_private_field_expression(self, it);
    }
}
