use crate::ast::{js_literal, module_export_name};
use oxc_ast::{ast::*, AstKind};
use oxc_semantic::Semantic;
use std::borrow::Cow;

#[derive(PartialEq, Eq)]
pub(super) enum Registration {
    Test,
    Suite,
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
    let (name, optional_name) = binding_name(semantic, binding)?;
    let kind = match (name.as_ref(), describe, curried) {
        ("test" | "it", false, false) => Registration::Test,
        ("test", true, _) | ("describe", false, _) => Registration::Suite,
        _ => return None,
    };
    let callback = match call.arguments.as_slice() {
        [callback] if optional_name || kind == Registration::Suite => callback,
        [_, callback] => callback,
        [_, second, last] => {
            // Vitest and Jest accept a timeout after the callback. Playwright
            // and Vitest also accept options before the callback.
            if inline_callback(second).is_some() {
                second
            } else {
                last
            }
        }
        _ => return None,
    };
    Some((kind, inline_callback(callback)?))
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
) -> Option<(Cow<'a, str>, bool)> {
    let scope = semantic.scoping();
    let Some(symbol) = scope
        .get_reference(identifier.reference_id.get()?)
        .symbol_id()
    else {
        return Some((identifier.name.as_str().into(), false));
    };
    let nodes = semantic.nodes();
    let declaration = scope.symbol_declaration(symbol);
    let AstKind::ImportDeclaration(import) = nodes.parent_kind(declaration) else {
        return None;
    };
    if import.import_kind.is_type() {
        return None;
    }
    let source = js_literal(&import.source);
    match nodes.kind(declaration) {
        AstKind::ImportSpecifier(specifier)
            if !specifier.import_kind.is_type()
                && matches!(
                    source.as_ref(),
                    "vitest" | "@jest/globals" | "@playwright/test" | "node:test"
                ) =>
        {
            Some((module_export_name(&specifier.imported), source == "node:test"))
        }
        AstKind::ImportDefaultSpecifier(_) if source == "node:test" => Some(("test".into(), true)),
        _ => None,
    }
}
