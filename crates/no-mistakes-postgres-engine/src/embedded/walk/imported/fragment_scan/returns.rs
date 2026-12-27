//! Whether exported callables can return a fragment.

use super::may_be_fragment;
use crate::embedded::walk::resolve::functions::reassigned::ReassignedNames;
use crate::embedded::walk::ScopeVisitor;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrowFunctionBody, BindingPattern, Declaration, ExportDefaultDeclarationKind, Expression,
    Function, FunctionBody, Program, Statement, VariableDeclaration,
};
use oxc_ast_visit::Visit;

/// Records whether every visible return of a top-level callable can be a
/// fragment. `false` is evidence too: it is what lets an importer bind an
/// ordinary scalar helper's result without treating every imported function
/// call as hidden SQL. A reassigned callable stays conservative.
pub(super) fn note_fragment_returns(visitor: &mut ScopeVisitor<'_>, program: &Program<'_>) {
    let reassigned = ReassignedNames::collect(program);
    for statement in &program.body {
        match statement {
            Statement::FunctionDeclaration(function) => {
                note_function(visitor, &reassigned, function);
            }
            Statement::VariableDeclaration(declaration) => {
                note_variables(visitor, &reassigned, declaration);
            }
            Statement::ExportDefaultDeclaration(export) => {
                if let ExportDefaultDeclarationKind::FunctionDeclaration(function) =
                    &export.declaration
                {
                    note_function(visitor, &reassigned, function);
                }
            }
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::FunctionDeclaration(function) => {
                    note_function(visitor, &reassigned, function);
                }
                Declaration::VariableDeclaration(declaration) => {
                    note_variables(visitor, &reassigned, declaration);
                }
                _ => {}
            },
            _ => {}
        }
    }
}

fn note_function(
    visitor: &mut ScopeVisitor<'_>,
    reassigned: &ReassignedNames,
    function: &Function<'_>,
) {
    let (Some(id), Some(body)) = (&function.id, &function.body) else {
        return;
    };
    if function.r#async || function.generator {
        visitor
            .function_return_fragments
            .insert(id.name.to_string(), false);
        return;
    }
    let fragment = reassigned.contains(id.name.as_str()) || body_fragment(visitor, body);
    visitor
        .function_return_fragments
        .insert(id.name.to_string(), fragment);
}

fn note_variables(
    visitor: &mut ScopeVisitor<'_>,
    reassigned: &ReassignedNames,
    declaration: &VariableDeclaration<'_>,
) {
    for declarator in &declaration.declarations {
        let (BindingPattern::BindingIdentifier(ident), Some(init)) =
            (&declarator.id, &declarator.init)
        else {
            continue;
        };
        let body = match unwrap_ts_wrappers(init) {
            Expression::FunctionExpression(function)
                if !function.r#async
                    && !function.generator
                    && function
                        .id
                        .as_ref()
                        .is_none_or(|id| id.name.as_str() == ident.name.as_str()) =>
            {
                function.body.as_ref().map(|body| Body::Statements(body))
            }
            Expression::ArrowFunctionExpression(arrow) if !arrow.r#async => match &arrow.body {
                ArrowFunctionBody::FunctionBody(body) => Some(Body::Statements(body)),
                other => other.as_expression().map(Body::Expression),
            },
            Expression::FunctionExpression(_) | Expression::ArrowFunctionExpression(_) => {
                visitor
                    .function_return_fragments
                    .insert(ident.name.to_string(), false);
                None
            }
            _ => None,
        };
        let Some(body) = body else {
            continue;
        };
        let fragment = reassigned.contains(ident.name.as_str())
            || match body {
                Body::Statements(body) => body_fragment(visitor, body),
                Body::Expression(expression) => may_be_fragment(visitor, expression),
            };
        visitor
            .function_return_fragments
            .insert(ident.name.to_string(), fragment);
    }
}

enum Body<'a> {
    Statements(&'a FunctionBody<'a>),
    Expression(&'a Expression<'a>),
}

fn body_fragment(visitor: &ScopeVisitor<'_>, body: &FunctionBody<'_>) -> bool {
    struct Scan<'v, 's> {
        visitor: &'v ScopeVisitor<'s>,
        fragment: bool,
    }

    impl<'a> Visit<'a> for Scan<'_, '_> {
        fn visit_return_statement(&mut self, statement: &oxc_ast::ast::ReturnStatement<'a>) {
            if statement
                .argument
                .as_ref()
                .is_some_and(|argument| may_be_fragment(self.visitor, argument))
            {
                self.fragment = true;
            }
        }

        fn visit_function(&mut self, _: &Function<'a>, _: oxc_syntax::scope::ScopeFlags) {}

        fn visit_arrow_function_expression(
            &mut self,
            _: &oxc_ast::ast::ArrowFunctionExpression<'a>,
        ) {
        }
    }

    let mut scan = Scan {
        visitor,
        fragment: false,
    };
    scan.visit_function_body(body);
    scan.fragment
}
