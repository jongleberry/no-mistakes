use super::{symbol, HashMap, Semantic, SymbolId};
use oxc_ast::ast::{CallExpression, Expression, NewExpression};
use oxc_ast::ast::{ImportDeclarationSpecifier, Program, Statement};
use oxc_ast::AstKind;
use std::borrow::Cow;

pub(super) fn imports<'a>(
    program: &'a Program<'a>,
) -> HashMap<SymbolId, (Cow<'a, str>, Cow<'a, str>)> {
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
            if let Some(id) = spec
                .local
                .symbol_id
                .get()
                .filter(|_| !spec.import_kind.is_type())
            {
                imports.insert(
                    id,
                    (
                        crate::ast::js_literal(&import.source),
                        crate::ast::module_export_name(&spec.imported),
                    ),
                );
            }
        }
    }
    imports
}

// An escaped instance can have its method or page replaced even when the
// binding is const. Only accept the one use as this call's receiver.
pub(super) fn navigation_target(
    semantic: &Semantic<'_>,
    call: &CallExpression<'_>,
    page: SymbolId,
    objects: &HashMap<SymbolId, (&NewExpression<'_>, bool)>,
) -> Option<(SymbolId, Option<String>, bool)> {
    let (callee, args, method, stable) = match &call.callee {
        Expression::StaticMemberExpression(member) if !member.optional => {
            let (new, stable) = match &member.object {
                Expression::NewExpression(new) => (new.as_ref(), true),
                Expression::Identifier(name) => {
                    let scope = semantic.scoping();
                    let id = scope.get_reference(name.reference_id.get()?).symbol_id()?;
                    let &(new, immutable) = objects.get(&id)?;
                    let stable = immutable && scope.get_resolved_references(id).all(|reference| {
                        matches!(semantic.nodes().kind(reference.node_id()), AstKind::IdentifierReference(r) if r.span == name.span)
                    });
                    (new, stable)
                }
                _ => return None,
            };
            (
                &new.callee,
                &new.arguments,
                Some(member.property.name.to_string()),
                stable,
            )
        }
        callee => (callee, &call.arguments, None, true),
    };
    let arg = args.first()?.as_expression()?;
    let Expression::Identifier(name) = arg else {
        return None;
    };
    if semantic
        .scoping()
        .get_reference(name.reference_id.get()?)
        .symbol_id()?
        != page
    {
        return None;
    }
    Some((
        symbol(semantic, callee)?,
        method,
        stable && symbol(semantic, arg).is_some(),
    ))
}

// The test path matcher recognizes syntax. In a nested suite, a local
// variable named test can have the same syntax and never register a test.
pub(super) fn module_test(semantic: &Semantic<'_>, mut callee: &Expression<'_>) -> bool {
    while let Expression::StaticMemberExpression(member) = callee {
        callee = &member.object;
    }
    let Expression::Identifier(id) = callee else {
        return false;
    };
    let scope = semantic.scoping();
    let binding = id
        .reference_id
        .get()
        .and_then(|r| scope.get_reference(r).symbol_id());
    binding == scope.get_root_binding(id.name)
}

// Keep possible calls inside control flow for diagnostics. After a branch we can
// no longer prove the callback reached a later statement with the same page.
pub(super) fn statements<'a>(body: &'a [Statement<'a>]) -> Vec<(&'a Statement<'a>, bool)> {
    let mut result = Vec::new();
    let mut stack: Vec<_> = body.iter().rev().collect();
    let mut certain = true;
    while let Some(statement) = stack.pop() {
        match statement {
            Statement::ExpressionStatement(_) | Statement::VariableDeclaration(_) => {
                result.push((statement, certain));
            }
            Statement::LabeledStatement(label) => stack.push(&label.body),
            Statement::BlockStatement(block) => stack.extend(block.body.iter().rev()),
            other => {
                certain = false;
                match other {
                    Statement::IfStatement(branch) => {
                        stack.extend(branch.alternate.iter());
                        stack.push(&branch.consequent);
                    }
                    Statement::ForStatement(s) => stack.push(&s.body),
                    Statement::ForInStatement(s) => stack.push(&s.body),
                    Statement::ForOfStatement(s) => stack.push(&s.body),
                    Statement::WhileStatement(s) => stack.push(&s.body),
                    Statement::DoWhileStatement(s) => stack.push(&s.body),
                    Statement::TryStatement(s) => {
                        if let Some(block) = &s.finalizer {
                            stack.extend(block.body.iter().rev());
                        }
                        if let Some(handler) = &s.handler {
                            stack.extend(handler.body.body.iter().rev());
                        }
                        stack.extend(s.block.body.iter().rev());
                    }
                    Statement::SwitchStatement(s) => {
                        for case in s.cases.iter().rev() {
                            stack.extend(case.consequent.iter().rev());
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    result
}
