use super::Runner;
use no_mistakes_ts_facts::ast::{js_literal, module_export_name};
use oxc_ast::{ast::IdentifierReference, AstKind};
use oxc_semantic::Semantic;
use std::borrow::Cow;

pub(super) fn binding_name<'a>(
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
        AstKind::ImportDefaultSpecifier(_) if runner == Runner::Node => {
            Some(("test".into(), runner))
        }
        _ => None,
    }
}
