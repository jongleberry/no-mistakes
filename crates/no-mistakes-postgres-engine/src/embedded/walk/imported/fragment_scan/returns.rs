//! Whether exported callables can return a fragment.

#[path = "scalar.rs"]
mod scalar;
use crate::embedded::helpers::ReturnKind;
use crate::embedded::walk::resolve::functions::reassigned::ReassignedNames;
use crate::embedded::walk::ScopeVisitor;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrowFunctionBody, BindingPattern, Declaration, ExportDefaultDeclarationKind, Expression,
    Function, FunctionBody, Program, Statement, VariableDeclaration,
};
use oxc_ast_visit::Visit;
use scalar::Scalar;
#[path = "lookup.rs"]
mod lookup;
#[path = "outputs.rs"]
mod outputs;

/// Only a proven scalar is safe without following additional return dependencies.
pub(super) fn note_fragment_returns(
    visitor: &mut ScopeVisitor<'_>,
    program: &Program<'_>,
    records: &crate::fx::FxHashSet<&str>,
) {
    let reassigned = ReassignedNames::collect(program);
    for statement in &program.body {
        match statement {
            Statement::FunctionDeclaration(function) => {
                note_function(visitor, &reassigned, function, records);
            }
            Statement::VariableDeclaration(declaration) => {
                note_variables(visitor, &reassigned, declaration);
            }
            Statement::ExportDefaultDeclaration(export) => {
                if let ExportDefaultDeclarationKind::FunctionDeclaration(function) =
                    &export.declaration
                {
                    note_function(visitor, &reassigned, function, records);
                }
            }
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::FunctionDeclaration(function) => {
                    note_function(visitor, &reassigned, function, records);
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
    records: &crate::fx::FxHashSet<&str>,
) {
    let (Some(id), Some(body)) = (&function.id, &function.body) else {
        return;
    };
    if function.generator {
        return;
    }
    let kind = if reassigned.contains(id.name.as_str()) {
        ReturnKind::Unknown
    } else {
        let scalar = Scalar::new(&visitor.stable_primitives, reassigned, &function.params);
        let tags = visitor.functions.imported_sql_tags();
        if !body_fragment(&scalar, body, |expr| {
            matches!(expr, Expression::CallExpression(call)
                if matches!(unwrap_ts_wrappers(&call.callee), Expression::Identifier(id)
                if !reassigned.contains(id.name.as_str()) && tags.returns_template(id.span.start)))
        }) {
            ReturnKind::Primitive
        } else if scalar.returns_data(body) {
            ReturnKind::Scalar
        } else {
            match lookup::classify(visitor, body, &function.params, records) {
                ReturnKind::Unknown => outputs::classify(visitor, body),
                known => known,
            }
        }
    };
    visitor
        .function_return_fragments
        .insert(id.name.to_string(), kind);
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
            Expression::FunctionExpression(function) if !function.generator => function
                .body
                .as_ref()
                .map(|body| Body::Statements(body, &function.params)),
            Expression::ArrowFunctionExpression(arrow) => match &arrow.body {
                ArrowFunctionBody::FunctionBody(body) => {
                    Some(Body::Statements(body, &arrow.params))
                }
                other => other
                    .as_expression()
                    .map(|expr| Body::Expression(expr, &arrow.params)),
            },
            _ => None,
        };
        let Some(body) = body else {
            continue;
        };
        let fragment = reassigned.contains(ident.name.as_str())
            || match body {
                Body::Statements(body, params) => {
                    let scalar = Scalar::new(&visitor.stable_primitives, reassigned, params);
                    !scalar.returns_data(body) && body_fragment(&scalar, body, |_| false)
                }
                Body::Expression(expression, params) => {
                    !Scalar::new(&visitor.stable_primitives, reassigned, params).data(expression)
                }
            };
        visitor.function_return_fragments.insert(
            ident.name.to_string(),
            if fragment {
                ReturnKind::Unknown
            } else {
                ReturnKind::Scalar
            },
        );
    }
}

enum Body<'a> {
    Statements(&'a FunctionBody<'a>, &'a oxc_ast::ast::FormalParameters<'a>),
    Expression(&'a Expression<'a>, &'a oxc_ast::ast::FormalParameters<'a>),
}

fn body_fragment(
    scalar: &Scalar<'_, '_>,
    body: &FunctionBody<'_>,
    local: impl Fn(&Expression<'_>) -> bool,
) -> bool {
    struct Scan<'v> {
        proven: &'v dyn Fn(&Expression<'_>) -> bool,
        fragment: bool,
    }

    impl<'a> Visit<'a> for Scan<'_> {
        fn visit_return_statement(&mut self, statement: &oxc_ast::ast::ReturnStatement<'a>) {
            if statement
                .argument
                .as_ref()
                .is_some_and(|argument| !(self.proven)(argument))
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
        proven: &|expr| scalar.proven(expr) || local(unwrap_ts_wrappers(expr)),
        fragment: false,
    };
    scan.visit_function_body(body);
    scan.fragment
}
