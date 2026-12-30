use super::Lowerer;
use crate::navigation::ir::{Expr, ExprId, UNKNOWN};
use oxc_ast::ast::{
    BlockStatement, CatchClause, Class, Decorator, Expression, ForInStatement, ForOfStatement,
    ForStatement, ForStatementLeft, Function, JSXElement, JSXFragment, ModuleDeclaration,
    ReturnStatement, SwitchStatement, TSEnumDeclaration, TSImportEqualsDeclaration,
    TSNamespaceDeclaration, TSType, TSTypeAnnotation, TSTypeParameterDeclaration,
    TSTypeParameterInstantiation, VariableDeclaration, VariableDeclarationKind,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;

/// Every statement kind not named here is walked, so calls inside it are
/// found. Types, JSX and decorators cannot navigate a page and are skipped.
impl<'a> Visit<'a> for Lowerer<'_> {
    fn visit_expression(&mut self, expression: &Expression<'a>) {
        self.expression(expression);
    }

    fn visit_variable_declaration(&mut self, declaration: &VariableDeclaration<'a>) {
        for declarator in &declaration.declarations {
            let value = declarator.init.as_ref().map(|init| self.expression(init));
            let scope = self.declaration_scope(declaration.kind);
            self.pattern(scope, &declarator.id, value);
            self.declared_type(scope, &declarator.id, declarator.type_annotation.as_deref());
        }
    }

    fn visit_function(&mut self, function: &Function<'a>, _flags: ScopeFlags) {
        let value = self.function(function);
        if let (Some(value), Some(id)) = (value, &function.id) {
            self.declare(self.context.scope, id.name.as_str(), Some(value));
        }
    }

    fn visit_class(&mut self, class: &Class<'a>) {
        let value = self.class(class);
        if let Some(id) = &class.id {
            self.declare(self.context.scope, id.name.as_str(), Some(value));
        }
    }

    fn visit_ts_enum_declaration(&mut self, declaration: &TSEnumDeclaration<'a>) {
        let value = self.enumeration(declaration);
        self.declare(
            self.context.scope,
            declaration.id.name.as_str(),
            Some(value),
        );
    }

    fn visit_ts_namespace_declaration(&mut self, declaration: &TSNamespaceDeclaration<'a>) {
        let value = self.namespace(declaration);
        self.declare(
            self.context.scope,
            declaration.id.name.as_str(),
            Some(value),
        );
    }

    fn visit_ts_import_equals_declaration(&mut self, import: &TSImportEqualsDeclaration<'a>) {
        self.import_equals(import);
    }

    fn visit_return_statement(&mut self, statement: &ReturnStatement<'a>) {
        let value = match &statement.argument {
            Some(argument) => self.expression(argument),
            None => self.push(Expr::Undefined),
        };
        self.file.returns.push((self.context.function, value));
    }

    fn visit_for_of_statement(&mut self, statement: &ForOfStatement<'a>) {
        self.in_scope(|lowerer| {
            let items = lowerer.expression(&statement.right);
            let item = lowerer.push(Expr::Elements(items));
            lowerer.loop_variable(&statement.left, item);
            lowerer.visit_statement(&statement.body);
        });
    }

    fn visit_for_in_statement(&mut self, statement: &ForInStatement<'a>) {
        self.in_scope(|lowerer| {
            lowerer.expression(&statement.right);
            lowerer.loop_variable(&statement.left, UNKNOWN);
            lowerer.visit_statement(&statement.body);
        });
    }

    fn visit_for_statement(&mut self, statement: &ForStatement<'a>) {
        self.in_scope(|lowerer| walk::walk_for_statement(lowerer, statement));
    }

    fn visit_block_statement(&mut self, block: &BlockStatement<'a>) {
        self.in_scope(|lowerer| walk::walk_block_statement(lowerer, block));
    }

    fn visit_switch_statement(&mut self, statement: &SwitchStatement<'a>) {
        self.in_scope(|lowerer| walk::walk_switch_statement(lowerer, statement));
    }

    fn visit_catch_clause(&mut self, clause: &CatchClause<'a>) {
        self.in_scope(|lowerer| {
            if let Some(parameter) = &clause.param {
                lowerer.pattern(lowerer.context.scope, &parameter.pattern, Some(UNKNOWN));
            }
            walk::walk_block_statement(lowerer, &clause.body);
        });
    }

    fn visit_module_declaration(&mut self, declaration: &ModuleDeclaration<'a>) {
        self.module_declaration(declaration);
    }

    fn visit_decorator(&mut self, _: &Decorator<'a>) {}
    fn visit_jsx_element(&mut self, _: &JSXElement<'a>) {}
    fn visit_jsx_fragment(&mut self, _: &JSXFragment<'a>) {}
    fn visit_ts_type(&mut self, _: &TSType<'a>) {}
    fn visit_ts_type_annotation(&mut self, _: &TSTypeAnnotation<'a>) {}
    fn visit_ts_type_parameter_declaration(&mut self, _: &TSTypeParameterDeclaration<'a>) {}
    fn visit_ts_type_parameter_instantiation(&mut self, _: &TSTypeParameterInstantiation<'a>) {}
}

impl<'a> Lowerer<'_> {
    fn declaration_scope(&self, kind: VariableDeclarationKind) -> super::ScopeId {
        if kind.is_var() {
            self.context.var_scope
        } else {
            self.context.scope
        }
    }

    fn loop_variable(&mut self, left: &ForStatementLeft<'a>, item: ExprId) {
        match left {
            ForStatementLeft::VariableDeclaration(declaration) => {
                let scope = self.declaration_scope(declaration.kind);
                for declarator in &declaration.declarations {
                    self.pattern(scope, &declarator.id, Some(item));
                }
            }
            left => {
                self.assign_target(left.to_assignment_target(), item);
            }
        }
    }
}
