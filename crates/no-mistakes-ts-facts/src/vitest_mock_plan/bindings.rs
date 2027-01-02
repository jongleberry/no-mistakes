use super::{factory, hoisted};
use crate::ast;
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, CallExpression, Expression, IdentifierReference, NewExpression};
use oxc_ast::AstKind;
use oxc_semantic::Semantic;
use rustc_hash::FxHashSet;

pub(super) fn is_mock_call_shape(expr: &Expression<'_>) -> bool {
    matches!(unwrap_ts_wrappers(expr), Expression::CallExpression(call) if is_mock_method_shape(call))
}

pub(super) fn is_mock_method_shape(call: &CallExpression<'_>) -> bool {
    member_method_name(call)
        .is_some_and(|name| matches!(name, "mock" | "doMock" | "unmock" | "doUnmock"))
}

pub(super) fn is_bypass_call_shape(call: &CallExpression<'_>) -> bool {
    if let Some(name) = member_method_name(call) {
        return matches!(
            name,
            "doMock" | "unmock" | "doUnmock" | "resetModules" | "importActual" | "requireActual"
        );
    }
    matches!(
        unwrap_ts_wrappers(&call.callee),
        Expression::Identifier(id) if matches!(id.name.as_str(), "eval" | "Function" | "requireActual")
    )
}

pub(super) fn is_new_function(new: &NewExpression<'_>) -> bool {
    matches!(unwrap_ts_wrappers(&new.callee), Expression::Identifier(id) if id.name == "Function")
}

pub(super) fn member_method_name<'a>(call: &CallExpression<'a>) -> Option<&'a str> {
    let member = unwrap_ts_wrappers(&call.callee).as_member_expression()?;
    member.static_property_name().and_then(|name| name.as_str())
}

pub(super) fn is_hoisted_vitest_object(
    ident: &IdentifierReference<'_>,
    semantic: &Semantic<'_>,
) -> bool {
    is_hoisted_vitest_binding(ident, semantic.scoping(), semantic.nodes())
}

pub(super) fn is_vitest_binding(ident: &IdentifierReference<'_>, semantic: &Semantic<'_>) -> bool {
    is_vitest_binding_ref(ident, semantic.scoping(), semantic.nodes())
}

/// True when `ident` references an unmutated `vi` or `vitest` import from `"vitest"`.
pub fn is_hoisted_vitest_binding(
    ident: &IdentifierReference<'_>,
    scoping: &oxc_semantic::Scoping,
    nodes: &oxc_semantic::AstNodes<'_>,
) -> bool {
    matches!(ident.name.as_str(), "vi" | "vitest") && is_vitest_binding_ref(ident, scoping, nodes)
}

/// True when `ident` resolves to an unmutated value import of `vi`/`vitest` from `"vitest"`.
pub fn is_vitest_binding_ref(
    ident: &IdentifierReference<'_>,
    scoping: &oxc_semantic::Scoping,
    nodes: &oxc_semantic::AstNodes<'_>,
) -> bool {
    let Some(symbol) = ident
        .reference_id
        .get()
        .and_then(|ref_id| scoping.get_reference(ref_id).symbol_id())
    else {
        return false;
    };
    !scoping
        .get_resolved_references(symbol)
        .any(|r| r.is_write())
        && is_vitest_import_declaration(scoping.symbol_declaration(symbol), nodes)
}

/// True when `declaration` is a non-type named import of `vi` or `vitest` from `"vitest"`.
pub fn is_vitest_import_declaration(
    declaration: oxc_semantic::NodeId,
    nodes: &oxc_semantic::AstNodes<'_>,
) -> bool {
    let AstKind::ImportSpecifier(spec) = nodes.kind(declaration) else {
        return false;
    };
    let AstKind::ImportDeclaration(import) = nodes.parent_kind(declaration) else {
        return false;
    };
    !spec.import_kind.is_type()
        && !import.import_kind.is_type()
        && ast::js_literal(&import.source) == "vitest"
        && matches!(
            ast::module_export_name(&spec.imported).as_ref(),
            "vi" | "vitest"
        )
}

pub(super) fn static_string_expr(expr: &Expression<'_>) -> Option<String> {
    match unwrap_ts_wrappers(expr) {
        Expression::StringLiteral(s) => Some(ast::js_literal(s).into_owned()),
        Expression::TemplateLiteral(t) if t.expressions.is_empty() => t
            .quasis
            .first()
            .map(|q| ast::template_quasi_text(q).into_owned()),
        _ => None,
    }
}

pub(super) fn mock_target_specifier(arg: &Expression<'_>) -> Option<(String, bool)> {
    match unwrap_ts_wrappers(arg) {
        Expression::ImportExpression(import) if import.options.is_none() => {
            Some((static_string_expr(&import.source)?, true))
        }
        other => Some((static_string_expr(other)?, false)),
    }
}

pub(super) fn proven_top_level_mock(
    call: &CallExpression<'_>,
    semantic: &Semantic<'_>,
    cache: &mut hoisted::HoistedCache,
) -> Option<(String, bool)> {
    if call.optional || call.arguments.len() != 2 {
        return None;
    }
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    if member.optional || member.property.name != "mock" {
        return None;
    }
    let Expression::Identifier(obj) = unwrap_ts_wrappers(&member.object) else {
        return None;
    };
    if !is_hoisted_vitest_object(obj, semantic) {
        return None;
    }
    let (spec, is_import_expr) = mock_target_specifier(call.arguments.first()?.as_expression()?)?;
    let factory_expr = unwrap_ts_wrappers(call.arguments.get(1)?.as_expression()?);
    factory::is_isolated_factory(factory_expr, semantic, cache).then_some((spec, is_import_expr))
}

pub(super) fn record_bypass_call(
    call: &CallExpression<'_>,
    semantic: Option<&Semantic<'_>>,
    bypassed: &mut FxHashSet<String>,
    global_bypass: &mut bool,
) {
    if let Some(name) = member_method_name(call) {
        match name {
            "resetModules" => *global_bypass = true,
            "mock" | "doMock" | "unmock" | "doUnmock" | "importActual" | "requireActual" => {
                record_first_arg(call, bypassed, global_bypass);
            }
            _ => {}
        }
        return;
    }
    if let Expression::Identifier(id) = unwrap_ts_wrappers(&call.callee) {
        if is_shadowed_non_global(id, semantic) {
            return;
        }
        match id.name.as_str() {
            "eval" | "Function" => *global_bypass = true,
            "requireActual" => record_first_arg(call, bypassed, global_bypass),
            _ => {}
        }
    }
}

fn record_first_arg(
    call: &CallExpression<'_>,
    bypassed: &mut FxHashSet<String>,
    global_bypass: &mut bool,
) {
    match call
        .arguments
        .first()
        .and_then(Argument::as_expression)
        .and_then(mock_target_specifier)
    {
        Some((spec, _)) => {
            bypassed.insert(spec);
        }
        None => *global_bypass = true,
    }
}

fn is_shadowed_non_global(id: &IdentifierReference<'_>, semantic: Option<&Semantic<'_>>) -> bool {
    let Some(semantic) = semantic else {
        return false;
    };
    id.reference_id
        .get()
        .and_then(|r| semantic.scoping().get_reference(r).symbol_id())
        .is_some()
}
