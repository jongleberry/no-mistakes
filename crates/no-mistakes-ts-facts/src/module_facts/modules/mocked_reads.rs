//! `import()` calls and `typeof import("x")` types that a test mock only uses
//! to name or type a module. They do not make their file an importer of an
//! export; symbol dependents and test plans still follow them.

use super::{
    loads, mocks, Argument, AstKind, BindingPattern, CallExpression, Expression, GetSpan,
    ImportExpression, Semantic, TSImportType, TypeScriptModuleFacts,
};
use oxc_syntax::{node::NodeId, symbol::SymbolId};

/// Records an `import()` that is the module argument of a Vitest or Jest mock or unmock
/// call, whatever the factory does.
pub(super) fn load(
    import: &ImportExpression<'_>,
    node: NodeId,
    semantic: &Semantic<'_>,
    facts: &mut TypeScriptModuleFacts,
) {
    let Some(AstKind::CallExpression(call)) = loads::unwrapped_parent(node, semantic) else {
        return;
    };
    let names_module = call
        .arguments
        .first()
        .is_some_and(|argument| argument.span() == import.span);
    if names_module && mocker(call, semantic).is_some_and(|(_, method)| is_mock(method)) {
        facts.mocked_loads.insert(import.span.start);
    }
}

/// Loading the real module inside its own mock factory must not turn
/// every mocked export into a live export.
pub(super) fn actual(
    call: &CallExpression<'_>,
    node: NodeId,
    semantic: &Semantic<'_>,
    facts: &mut TypeScriptModuleFacts,
) {
    let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
        return;
    };
    if !matches!(
        member.property.name.as_str(),
        "importActual" | "requireActual"
    ) {
        return;
    }
    let Some(specifier) = call.arguments.first().and_then(module_name) else {
        return;
    };
    if factory(node, &specifier, semantic).is_some() {
        facts.mocked_loads.insert(call.span.start);
    }
}

/// Records a whole-module type that only types a mocked module: the type
/// argument of its `mock` or `doMock` call, or, inside its factory, the type
/// argument of `importOriginal`, `vi.importActual` or `jest.requireActual`, an
/// `as` type or a type annotation. Outside a factory, the last two calls are how
/// a test reaches the real export, so their type still counts.
pub(super) fn inline_type(
    value: &TSImportType<'_>,
    node: NodeId,
    semantic: &Semantic<'_>,
    facts: &mut TypeScriptModuleFacts,
) {
    if value.qualifier.is_some() {
        return;
    }
    let nodes = semantic.nodes();
    let query = nodes.parent_id(node);
    let AstKind::TSTypeQuery(_) = nodes.kind(query) else {
        return;
    };
    let specifier = crate::ast::js_literal(&value.source);
    let mocked = match nodes.parent_kind(query) {
        AstKind::TSTypeParameterInstantiation(_) => {
            type_argument(nodes.parent_id(query), &specifier, semantic)
        }
        AstKind::TSAsExpression(_) | AstKind::TSTypeAnnotation(_) => {
            factory(query, &specifier, semantic).is_some()
        }
        _ => false,
    };
    if mocked {
        facts.mocked_types.insert(value.span.start);
    }
}

fn type_argument(list: NodeId, specifier: &str, semantic: &Semantic<'_>) -> bool {
    let AstKind::CallExpression(call) = semantic.nodes().parent_kind(list) else {
        return false;
    };
    if let Expression::Identifier(callee) = call.callee.get_inner_expression() {
        let symbol = callee
            .reference_id
            .get()
            .and_then(|id| semantic.scoping().get_reference(id).symbol_id());
        return symbol.is_some() && factory(list, specifier, semantic) == Some(symbol);
    }
    if call.arguments.first().and_then(module_name).as_deref() != Some(specifier) {
        return false;
    }
    match mocker(call, semantic) {
        Some((_, "mock" | "doMock")) => true,
        Some((Mocker::Vitest, "importActual") | (Mocker::Jest, "requireActual")) => {
            factory(list, specifier, semantic).is_some()
        }
        _ => false,
    }
}

/// The first-parameter symbol of the nearest enclosing factory of a mock of
/// `specifier`.
fn factory(node: NodeId, specifier: &str, semantic: &Semantic<'_>) -> Option<Option<SymbolId>> {
    let nodes = semantic.nodes();
    nodes.ancestors(node).find_map(|ancestor| {
        let (span, params) = match ancestor.kind() {
            AstKind::ArrowFunctionExpression(function) => (function.span, &function.params),
            AstKind::Function(function) => (function.span, &function.params),
            _ => return None,
        };
        let AstKind::CallExpression(call) = nodes.parent_kind(ancestor.id()) else {
            return None;
        };
        let [module, factory] = call.arguments.as_slice() else {
            return None;
        };
        if factory.span() != span
            || !mocker(call, semantic).is_some_and(|(_, method)| is_mock(method))
            || module_name(module).as_deref() != Some(specifier)
        {
            return None;
        }
        Some(match params.items.first().map(|item| &item.pattern) {
            Some(BindingPattern::BindingIdentifier(id)) => id.symbol_id.get(),
            _ => None,
        })
    })
}

/// The module a `"x"` or `import("x")` argument names.
fn module_name<'a>(argument: &'a Argument<'_>) -> Option<std::borrow::Cow<'a, str>> {
    match argument.as_expression()?.get_inner_expression() {
        Expression::StringLiteral(value) => Some(crate::ast::js_literal(value)),
        Expression::ImportExpression(import) => match import.source.get_inner_expression() {
            Expression::StringLiteral(value) => Some(crate::ast::js_literal(value)),
            _ => None,
        },
        _ => None,
    }
}

fn is_mock(method: &str) -> bool {
    matches!(method, "mock" | "doMock" | "unmock" | "doUnmock")
}

#[derive(Clone, Copy)]
enum Mocker {
    Vitest,
    Jest,
}

/// `vi.x()` or `jest.x()`, on the unbound global or the test library's import.
fn mocker<'a>(call: &'a CallExpression<'_>, semantic: &Semantic<'_>) -> Option<(Mocker, &'a str)> {
    let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
        return None;
    };
    let Expression::Identifier(object) = member.object.get_inner_expression() else {
        return None;
    };
    let mocker = match object.name.as_str() {
        "vi" | "vitest" => Mocker::Vitest,
        "jest" => Mocker::Jest,
        _ => return None,
    };
    let symbol = object
        .reference_id
        .get()
        .and_then(|id| semantic.scoping().get_reference(id).symbol_id());
    let trusted = symbol.is_none_or(|symbol| {
        let declaration = semantic.scoping().symbol_declaration(symbol);
        match mocker {
            Mocker::Vitest => mocks::vitest_binding(declaration, semantic),
            Mocker::Jest => matches!(
                semantic.nodes().parent_kind(declaration),
                AstKind::ImportDeclaration(import)
                    if crate::ast::js_literal(&import.source) == "@jest/globals"
            ),
        }
    });
    trusted.then(|| (mocker, member.property.name.as_str()))
}
