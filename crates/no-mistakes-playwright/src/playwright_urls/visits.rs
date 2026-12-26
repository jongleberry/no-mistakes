//! Exact cross-file navigation evidence. The planner can follow possible
//! branches too, but a coverage edge requires the call to run the navigation.
use crate::test_calls::{TestOccurrence, TestOccurrenceScope, TestStatus};
use no_mistakes_ts_analysis::text::byte_offset_to_line;
use oxc_ast::ast::{
    Argument, ArrowFunctionBody, CallExpression, Expression, ImportDeclarationSpecifier, Program,
    Statement,
};
use oxc_semantic::{Semantic, SymbolId};
use std::collections::HashMap;

mod exports;
pub use exports::targets;

/// A class binding can stay constant while its prototype is replaced.
/// Only direct construction keeps the method proof local to the declaration.
pub fn construction_only(semantic: &Semantic<'_>, id: SymbolId) -> bool {
    let nodes = semantic.nodes();
    semantic.scoping().get_resolved_references(id).all(|reference| {
        let node = reference.node_id();
        matches!(
            (nodes.kind(node), nodes.parent_kind(node)),
            (oxc_ast::AstKind::IdentifierReference(name), oxc_ast::AstKind::NewExpression(new))
                if matches!(&new.callee, Expression::Identifier(callee) if callee.span == name.span)
        )
    })
}

#[derive(Debug, Eq, PartialEq)]
pub struct Target {
    pub export: String,
    pub method: Option<String>,
    pub url: Option<String>,
}

pub struct Visit {
    pub certain: bool,
    pub module: String,
    pub export: String,
    pub method: Option<String>,
}

fn awaited<'a>(statement: &'a Statement<'a>) -> Option<&'a CallExpression<'a>> {
    let Statement::ExpressionStatement(statement) = statement else {
        return None;
    };
    let Expression::AwaitExpression(wait) = &statement.expression else {
        return None;
    };
    let Expression::CallExpression(call) = &wait.argument else {
        return None;
    };
    (!call.optional).then_some(call)
}

fn symbol(semantic: &Semantic<'_>, expr: &Expression<'_>) -> Option<SymbolId> {
    let Expression::Identifier(id) = expr else {
        return None;
    };
    let scope = semantic.scoping();
    let id = scope.get_reference(id.reference_id.get()?).symbol_id()?;
    (!scope.symbol_is_mutated(id)).then_some(id)
}

/// A direct statement of the test callback, never an uncalled closure or
/// a conditional path. Resolve the callee and page by symbol, not spelling.
pub fn calls(
    program: &Program<'_>,
    source: &str,
    semantic: &Semantic<'_>,
) -> Vec<TestOccurrence<Visit>> {
    let mut imports = HashMap::new();
    for statement in &program.body {
        let Statement::ImportDeclaration(import) = statement else {
            continue;
        };
        if import.import_kind.is_type() {
            continue;
        }
        for specifier in import.specifiers.iter().flatten() {
            let ImportDeclarationSpecifier::ImportSpecifier(spec) = specifier else {
                continue;
            };
            if !spec.import_kind.is_type() {
                imports.insert(
                    spec.local.symbol_id.get(),
                    (
                        crate::ast::js_literal(&import.source),
                        crate::ast::module_export_name(&spec.imported),
                    ),
                );
            }
        }
    }
    let mut visits = Vec::new();
    let mut suites = vec![(program.body.as_slice(), TestStatus::Active, Vec::new())];
    while let Some((statements, mut annotation, path)) = suites.pop() {
        for statement in statements {
            let Statement::ExpressionStatement(statement) = statement else {
                continue;
            };
            let Expression::CallExpression(test) = &statement.expression else {
                continue;
            };
            if !receiver::module_test(semantic, &test.callee) {
                continue;
            }
            let Some((index, status)) =
                crate::test_calls::test_callback_traversal(test, annotation)
            else {
                if let Some(status) = crate::test_calls::annotation_status_for_call(test) {
                    annotation = crate::test_calls::merge_annotation_status(annotation, status);
                }
                continue;
            };
            let Some(Argument::ArrowFunctionExpression(callback)) = test.arguments.get(index)
            else {
                continue;
            };
            let ArrowFunctionBody::FunctionBody(body) = &callback.body else {
                continue;
            };
            if let Some(name) = crate::test_calls::describe_name(test) {
                let mut nested = path.clone();
                nested.push(name);
                suites.push((&body.statements, status, nested));
                continue;
            }
            let Some(page) = crate::test_flow::page_parameter(&callback.params) else {
                continue;
            };
            let mut status = status;
            let mut objects = HashMap::new();
            for (statement, unconditional) in receiver::statements(&body.statements) {
                if let Statement::ExpressionStatement(expr) = statement {
                    if let Expression::CallExpression(call) = &expr.expression {
                        if let Some(local) = crate::test_calls::annotation_status_for_call(call) {
                            let local = if unconditional {
                                local
                            } else {
                                TestStatus::Conditional
                            };
                            status = crate::test_calls::merge_annotation_status(status, local);
                        }
                    }
                }
                if let Statement::VariableDeclaration(vars) = statement {
                    for binding in &vars.declarations {
                        if let (
                            oxc_ast::ast::BindingPattern::BindingIdentifier(id),
                            Some(Expression::NewExpression(new)),
                        ) = (&binding.id, &binding.init)
                        {
                            if let Some(id) = id.symbol_id.get() {
                                objects.insert(id, (new.as_ref(), vars.kind.is_const()));
                            }
                        }
                    }
                }
                let Some(call) = awaited(statement) else {
                    continue;
                };
                let Some((id, method, certain)) =
                    receiver::navigation_target(semantic, call, page, &objects)
                else {
                    continue;
                };
                let Some((module, export)) = imports.get(&Some(id)) else {
                    continue;
                };

                visits.push(TestOccurrence {
                    value: Visit {
                        certain: unconditional
                            && certain
                            && (method.is_none() || construction_only(semantic, id)),
                        module: module.to_string(),
                        export: export.to_string(),
                        method,
                    },
                    status,
                    scope: TestOccurrenceScope::Test,
                    test_name: crate::test_calls::test_callback_identity(test),
                    describe_path: path.clone(),
                    line: byte_offset_to_line(source, call.span.start as usize),
                });
            }
        }
    }
    visits
}

mod classes;
mod receiver;
