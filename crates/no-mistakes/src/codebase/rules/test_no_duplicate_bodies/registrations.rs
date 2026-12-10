use crate::ast::{js_literal, module_export_name};
use oxc_ast::{ast::*, AstKind};
use oxc_semantic::Semantic;
use std::borrow::Cow;

#[derive(PartialEq, Eq)]
pub(super) enum Registration {
    Test,
    Suite,
    RejectedSuite,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Runner {
    Global,
    Jest,
    Node,
    Playwright,
    Vitest,
}

pub(super) fn registration<'a>(
    semantic: &Semantic<'a>,
    call: &'a CallExpression<'a>,
) -> Option<(Registration, &'a Expression<'a>)> {
    let (callee, curried) = match call.callee.get_inner_expression() {
        Expression::CallExpression(call) if !call.optional => (&call.callee, true),
        Expression::TaggedTemplateExpression(template) => (&template.tag, true),
        callee => (callee, false),
    };
    let (binding, describe) = registration_binding(callee, curried)?;
    let (name, runner) = binding_name(semantic, binding)?;
    let kind = match (name.as_ref(), describe, curried) {
        ("test" | "it", false, false) => Registration::Test,
        ("test", true, _) | ("describe", false, _) => Registration::Suite,
        ("suite", false, false) if runner == Runner::Node => Registration::Suite,
        _ => return None,
    };
    let args = call.arguments.as_slice();
    if let Some(callback) = registered_callback(runner, &kind, args) {
        return Some((kind, callback));
    }
    if kind == Registration::Suite {
        return args.iter().find_map(inline_callback).map(|callback| (Registration::RejectedSuite, callback));
    }
    None
}

fn registered_callback<'a>(
    runner: Runner,
    kind: &Registration,
    args: &'a [Argument<'a>],
) -> Option<&'a Expression<'a>> {
    match args {
        [callback] if runner == Runner::Node || (runner == Runner::Playwright && *kind == Registration::Suite) => {
            inline_callback(callback)
        }
        [_, callback] => inline_callback(callback),
        [_, second, last] => match runner {
            Runner::Node | Runner::Playwright => inline_callback(last),
            Runner::Vitest | Runner::Global => inline_callback(last).or_else(|| callback_with_timeout(second, last)),
            Runner::Jest => callback_with_timeout(second, last),
        },
        _ => None,
    }
}

fn callback_with_timeout<'a>(
    callback: &'a Argument<'a>,
    timeout: &'a Argument<'a>,
) -> Option<&'a Expression<'a>> {
    if matches!(timeout.as_expression()?.get_inner_expression(), Expression::ObjectExpression(_)) {
        return None;
    }
    inline_callback(callback)
}

fn inline_callback<'a>(arg: &'a Argument<'a>) -> Option<&'a Expression<'a>> {
    let value = arg.as_expression()?.get_inner_expression();
    matches!(
        value,
        Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)
    )
    .then_some(value)
}

fn registration_binding<'a>(
    mut callee: &'a Expression<'a>,
    curried: bool,
) -> Option<(&'a IdentifierReference<'a>, bool)> {
    let mut describe = false;
    while let Expression::StaticMemberExpression(member) = callee {
        match member.property.name.as_str() {
            "only" | "skip" | "concurrent" | "serial" | "parallel" => {}
            "skipIf" | "runIf" | "each" | "for" if curried => {}
            "describe" if !describe => describe = true,
            _ => return None,
        }
        callee = member.object.get_inner_expression();
    }
    let Expression::Identifier(identifier) = callee else {
        return None;
    };
    Some((identifier, describe))
}

fn binding_name<'a>(
    semantic: &Semantic<'a>,
    identifier: &'a IdentifierReference<'a>,
) -> Option<(Cow<'a, str>, Runner)> {
    let scope = semantic.scoping();
    let Some(symbol) = scope
        .get_reference(identifier.reference_id.get()?)
        .symbol_id()
    else {
        return Some((identifier.name.as_str().into(), Runner::Global));
    };
    let nodes = semantic.nodes();
    let declaration = scope.symbol_declaration(symbol);
    let AstKind::ImportDeclaration(import) = nodes.parent_kind(declaration) else {
        return None;
    };
    if import.import_kind.is_type() {
        return None;
    }
    let runner = match js_literal(&import.source).as_ref() {
        "vitest" => Runner::Vitest,
        "@jest/globals" => Runner::Jest,
        "@playwright/test" => Runner::Playwright,
        "node:test" => Runner::Node,
        _ => return None,
    };
    match nodes.kind(declaration) {
        AstKind::ImportSpecifier(specifier) if !specifier.import_kind.is_type() => {
            Some((module_export_name(&specifier.imported), runner))
        }
        AstKind::ImportDefaultSpecifier(_) if runner == Runner::Node => Some(("test".into(), runner)),
        _ => None,
    }
}
