use super::csp_strings::{
    is_csp_identifier, is_static_csp_policy_string, try_collect_array, try_collect_binary,
    try_collect_call, try_collect_conditional, try_collect_logical, try_collect_object,
    try_collect_template, CspExprResult,
};
use super::jsx::record_jsx_element;
use super::url::is_global_or_bare;
use super::OriginVisitor;
use crate::csp_allowed_origins::CspDirective;
use oxc_ast::ast::{
    ArrayExpression, ArrowFunctionExpression, BinaryExpression, BlockStatement, CallExpression,
    CatchClause, ConditionalExpression, ForInStatement, ForOfStatement, ForStatement, Function,
    JSXOpeningElement, LogicalExpression, NewExpression, ObjectExpression, ReturnStatement,
    StaticBlock, StringLiteral, SwitchStatement, TSModuleBlock, TSType, TemplateLiteral,
    VariableDeclaration, VariableDeclarationKind,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;
use std::sync::Arc;

impl<'a> Visit<'a> for OriginVisitor<'_> {
    fn visit_ts_type(&mut self, _it: &TSType<'a>) {}

    fn visit_string_literal(&mut self, lit: &StringLiteral<'a>) {
        if self.csp_depth == 0 {
            let value = no_mistakes_ts_facts::ast::js_literal(lit);
            if is_static_csp_policy_string(&value) {
                self.collected.csp_strings.push(value.into_owned());
            }
        }
    }

    fn visit_template_literal(&mut self, tpl: &TemplateLiteral<'a>) {
        let source = self.source;
        let arrays = Arc::clone(&self.arrays);
        let result = if self.csp_depth == 0 {
            try_collect_template(tpl, source, &mut self.collected, &arrays, &self.scopes)
        } else {
            CspExprResult::Ignored
        };
        self.apply_csp_result(result, |this| walk::walk_template_literal(this, tpl));
    }

    fn visit_array_expression(&mut self, array: &ArrayExpression<'a>) {
        let source = self.source;
        let arrays = Arc::clone(&self.arrays);
        let result = if self.csp_depth == 0 {
            try_collect_array(array, source, &mut self.collected, &arrays, &self.scopes)
        } else {
            CspExprResult::Ignored
        };
        self.apply_csp_result(result, |this| walk::walk_array_expression(this, array));
    }

    fn visit_object_expression(&mut self, obj: &ObjectExpression<'a>) {
        let arrays = Arc::clone(&self.arrays);
        let result = if self.csp_depth == 0 {
            try_collect_object(obj, self.source, &mut self.collected, &arrays, &self.scopes)
        } else {
            CspExprResult::Ignored
        };
        self.apply_csp_result(result, |this| walk::walk_object_expression(this, obj));
    }

    fn visit_binary_expression(&mut self, expr: &BinaryExpression<'a>) {
        let source = self.source;
        let arrays = Arc::clone(&self.arrays);
        let result = if self.csp_depth == 0 {
            try_collect_binary(expr, source, &mut self.collected, &arrays, &self.scopes)
        } else {
            CspExprResult::Ignored
        };
        self.apply_csp_result(result, |this| walk::walk_binary_expression(this, expr));
    }

    fn visit_conditional_expression(&mut self, expr: &ConditionalExpression<'a>) {
        self.visit_csp_expr(
            |_| try_collect_conditional(expr),
            |this| walk::walk_conditional_expression(this, expr),
        );
    }

    fn visit_logical_expression(&mut self, expr: &LogicalExpression<'a>) {
        self.visit_csp_expr(
            |_| try_collect_logical(expr),
            |this| walk::walk_logical_expression(this, expr),
        );
    }

    fn visit_jsx_opening_element(&mut self, element: &JSXOpeningElement<'a>) {
        record_jsx_element(&mut self.collected, self.source, element, &self.scopes);
        walk::walk_jsx_opening_element(self, element);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if is_global_or_bare(&call.callee, &["fetch"]) {
            self.record_first_arg(&call.arguments, CspDirective::Connect);
        }
        let source = self.source;
        let arrays = Arc::clone(&self.arrays);
        let result = if self.csp_depth == 0 {
            try_collect_call(call, source, &mut self.collected, &arrays, &self.scopes)
        } else {
            CspExprResult::Ignored
        };
        self.apply_csp_result(result, |this| walk::walk_call_expression(this, call));
    }

    fn visit_new_expression(&mut self, expr: &NewExpression<'a>) {
        if is_global_or_bare(&expr.callee, &["WebSocket", "EventSource"]) {
            self.record_first_arg(&expr.arguments, CspDirective::Connect);
        }
        walk::walk_new_expression(self, expr);
    }

    fn visit_function(&mut self, func: &Function<'a>, flags: ScopeFlags) {
        let name = func.id.as_ref().map(|id| id.name.as_str());
        let is_csp = self.csp_depth == 0 && name.is_some_and(is_csp_identifier);
        let prev = std::mem::replace(&mut self.in_csp_fn, is_csp);
        let (s0, u0) = self.counts();
        let stmts = func
            .body
            .as_ref()
            .map_or(&[][..], |b| b.statements.as_slice());
        self.push_statement_scope(stmts, true);
        self.scopes.define_unknown_params(&func.params);
        walk::walk_function(self, func, flags);
        self.scopes.pop_scope();
        self.in_csp_fn = prev;
        if let Some(name) = name.filter(|_| is_csp) {
            self.note_resolved_binding(name, s0, u0);
        }
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        let prev = std::mem::replace(&mut self.in_csp_fn, false);
        let stmts =
            no_mistakes_ts_facts::ast::arrow_function_body_statements(&arrow.body).unwrap_or(&[]);
        self.push_statement_scope(stmts, true);
        self.scopes.define_unknown_params(&arrow.params);
        walk::walk_arrow_function_expression(self, arrow);
        self.scopes.pop_scope();
        self.in_csp_fn = prev;
    }

    fn visit_block_statement(&mut self, block: &BlockStatement<'a>) {
        self.push_statement_scope(&block.body, false);
        walk::walk_block_statement(self, block);
        self.scopes.pop_scope();
    }

    fn visit_catch_clause(&mut self, clause: &CatchClause<'a>) {
        self.visit_scoped_catch(clause);
    }

    fn visit_for_statement(&mut self, stmt: &ForStatement<'a>) {
        self.visit_scoped_for(stmt);
    }

    fn visit_for_in_statement(&mut self, stmt: &ForInStatement<'a>) {
        self.visit_scoped_for_in(stmt);
    }

    fn visit_for_of_statement(&mut self, stmt: &ForOfStatement<'a>) {
        self.visit_scoped_for_of(stmt);
    }

    fn visit_switch_statement(&mut self, stmt: &SwitchStatement<'a>) {
        self.visit_scoped_switch(stmt);
    }

    fn visit_static_block(&mut self, block: &StaticBlock<'a>) {
        self.push_statement_scope(&block.body, true);
        walk::walk_static_block(self, block);
        self.scopes.pop_scope();
    }

    fn visit_ts_module_block(&mut self, block: &TSModuleBlock<'a>) {
        self.push_statement_scope(&block.body, true);
        walk::walk_ts_module_block(self, block);
        self.scopes.pop_scope();
    }

    fn visit_return_statement(&mut self, ret: &ReturnStatement<'a>) {
        if self.in_csp_fn && self.csp_depth == 0 {
            if let Some(arg) = &ret.argument {
                self.walk_csp_value_expr(arg);
                return;
            }
        }
        walk::walk_return_statement(self, ret);
    }

    fn visit_variable_declaration(&mut self, decl: &VariableDeclaration<'a>) {
        let is_const = decl.kind == VariableDeclarationKind::Const;
        for declarator in &decl.declarations {
            self.visit_declarator_with_kind(declarator, is_const);
        }
    }
}
