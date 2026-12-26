//! One pass over a module for what a helper walker cannot see where it stands.

use super::sql_summary::{SqlNames, SqlSummary};
use crate::fx::FxHashSet;
use oxc_ast::ast::{
    AssignmentExpression, CallExpression, CatchParameter, Class, ConditionalExpression,
    Declaration, DoWhileStatement, ExportDeclaration, ExportDefaultDeclaration,
    ExportDefaultDeclarationKind, ExpressionStatement, ForInStatement, ForOfStatement,
    ForStatement, FormalParameter, FormalParameterRest, Function, IfStatement, ImportDeclaration,
    Program, TSEnumDeclaration, UnaryExpression, UnaryOperator, VariableDeclaration,
    WhileStatement,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;

#[derive(Default)]
pub(super) struct ModuleScan {
    pub(super) stores: super::identity::Stores,
    /// Spans of the calls whose result is dropped or only tested.
    pub(super) unused_results: FxHashSet<(u32, u32)>,
    /// What each name of the file can hold.
    pub(super) sql: SqlNames,
}

pub(super) fn scan(program: &Program<'_>) -> ModuleScan {
    let mut scan = ModuleScan::default();
    scan.visit_program(program);
    scan
}

impl<'a> Visit<'a> for ModuleScan {
    fn visit_function_body(&mut self, body: &oxc_ast::ast::FunctionBody<'a>) {
        self.stores.body(body);
        walk::walk_function_body(self, body);
    }
    fn visit_binary_expression(&mut self, expr: &oxc_ast::ast::BinaryExpression<'a>) {
        self.stores.comparison(expr);
        walk::walk_binary_expression(self, expr);
    }
    fn visit_identifier_reference(&mut self, id: &oxc_ast::ast::IdentifierReference<'a>) {
        self.stores.reference(id);
    }

    fn visit_variable_declaration(&mut self, decl: &VariableDeclaration<'a>) {
        self.sql.declaration(decl);
        walk::walk_variable_declaration(self, decl);
    }

    // A parameter is a listed limit: only its default is read.
    fn visit_formal_parameter(&mut self, param: &FormalParameter<'a>) {
        let mut value = SqlSummary::default();
        if let Some(init) = &param.initializer {
            super::sql_text::summarize(init, &mut value);
        }
        self.sql.pattern(&param.pattern, &value);
        walk::walk_formal_parameter(self, param);
    }

    fn visit_formal_parameter_rest(&mut self, rest: &FormalParameterRest<'a>) {
        self.sql
            .pattern(&rest.rest.argument, &SqlSummary::default());
        walk::walk_formal_parameter_rest(self, rest);
    }

    fn visit_catch_parameter(&mut self, param: &CatchParameter<'a>) {
        self.sql.pattern(&param.pattern, &SqlSummary::default());
        walk::walk_catch_parameter(self, param);
    }

    fn visit_function(&mut self, function: &Function<'a>, flags: ScopeFlags) {
        if let Some(id) = &function.id {
            self.sql.bind(&id.name, &SqlSummary::default());
        }
        walk::walk_function(self, function, flags);
    }

    fn visit_class(&mut self, class: &Class<'a>) {
        self.sql.class(class);
        walk::walk_class(self, class);
    }

    fn visit_ts_enum_declaration(&mut self, decl: &TSEnumDeclaration<'a>) {
        self.sql.enumeration(decl);
        walk::walk_ts_enum_declaration(self, decl);
    }

    fn visit_export_declaration(&mut self, decl: &ExportDeclaration<'a>) {
        if let Declaration::TSEnumDeclaration(declaration) = &decl.declaration {
            let name = declaration.id.name.to_string();
            self.sql.exported_enums.insert(name);
        }
        walk::walk_export_declaration(self, decl);
    }

    fn visit_import_declaration(&mut self, decl: &ImportDeclaration<'a>) {
        if !decl.import_kind.is_type() {
            for specifier in decl.specifiers.iter().flatten() {
                self.sql.imports.insert(specifier.local().name.to_string());
            }
        }
        walk::walk_import_declaration(self, decl);
    }

    fn visit_export_default_declaration(&mut self, decl: &ExportDefaultDeclaration<'a>) {
        if !matches!(
            decl.declaration,
            ExportDefaultDeclarationKind::Identifier(_)
        ) {
            let mut value = SqlSummary::default();
            if let ExportDefaultDeclarationKind::ClassDeclaration(class) = &decl.declaration {
                value
                    .names
                    .insert((super::sql_class::class_key(class), None));
            } else if let Some(expr) = decl.declaration.as_expression() {
                super::sql_text::summarize(expr, &mut value);
            }
            self.sql.bind("default", &value);
        }
        walk::walk_export_default_declaration(self, decl);
    }

    fn visit_assignment_expression(&mut self, expr: &AssignmentExpression<'a>) {
        self.sql.assignment(expr);
        walk::walk_assignment_expression(self, expr);
    }

    fn visit_for_of_statement(&mut self, stmt: &ForOfStatement<'a>) {
        walk::walk_for_of_statement(self, stmt);
        self.sql.loop_value(&stmt.left, &stmt.right);
    }

    fn visit_for_in_statement(&mut self, stmt: &ForInStatement<'a>) {
        walk::walk_for_in_statement(self, stmt);
        self.sql.loop_value(&stmt.left, &stmt.right);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.sql.mutation(call);
        walk::walk_call_expression(self, call);
    }

    fn visit_expression_statement(&mut self, stmt: &ExpressionStatement<'a>) {
        self.dropped(&stmt.expression);
        walk::walk_expression_statement(self, stmt);
    }

    fn visit_if_statement(&mut self, stmt: &IfStatement<'a>) {
        self.condition(&stmt.test);
        walk::walk_if_statement(self, stmt);
    }

    fn visit_while_statement(&mut self, stmt: &WhileStatement<'a>) {
        self.condition(&stmt.test);
        walk::walk_while_statement(self, stmt);
    }

    fn visit_do_while_statement(&mut self, stmt: &DoWhileStatement<'a>) {
        self.condition(&stmt.test);
        walk::walk_do_while_statement(self, stmt);
    }

    fn visit_for_statement(&mut self, stmt: &ForStatement<'a>) {
        if let Some(test) = &stmt.test {
            self.condition(test);
        }
        walk::walk_for_statement(self, stmt);
    }

    fn visit_conditional_expression(&mut self, expr: &ConditionalExpression<'a>) {
        self.condition(&expr.test);
        walk::walk_conditional_expression(self, expr);
    }

    fn visit_unary_expression(&mut self, expr: &UnaryExpression<'a>) {
        if matches!(
            expr.operator,
            UnaryOperator::LogicalNot | UnaryOperator::Typeof
        ) {
            self.condition(&expr.argument);
        }
        walk::walk_unary_expression(self, expr);
    }
}
