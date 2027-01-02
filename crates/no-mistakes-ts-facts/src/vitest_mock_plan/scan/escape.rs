use oxc_ast::ast::{ImportDeclarationSpecifier, Program, Statement};
use oxc_ast::AstKind;
use oxc_semantic::Semantic;
use oxc_span::GetSpan;
use rustc_hash::FxHashSet;

pub(in crate::vitest_mock_plan) fn collect_vitest_local_names(
    program: &Program<'_>,
) -> FxHashSet<String> {
    let mut names = FxHashSet::default();
    for stmt in &program.body {
        let Statement::ImportDeclaration(decl) = stmt else {
            continue;
        };
        if decl.import_kind.is_type() || crate::ast::js_literal(&decl.source) != "vitest" {
            continue;
        }
        let Some(specifiers) = &decl.specifiers else {
            continue;
        };
        for spec in specifiers {
            if let ImportDeclarationSpecifier::ImportSpecifier(spec) = spec {
                if !spec.import_kind.is_type()
                    && matches!(
                        crate::ast::module_export_name(&spec.imported).as_ref(),
                        "vi" | "vitest"
                    )
                {
                    names.insert(spec.local.name.to_string());
                }
            }
        }
    }
    names
}

/// Returns true when any non-type reference to an imported `vi`/`vitest` binding
/// escapes a static member access (e.g. `const { importActual } = vi` or `vi[m](...)`),
/// or reads a bypass property without calling it (e.g. `const load = vi.importActual`).
pub(in crate::vitest_mock_plan) fn has_escaping_vitest_binding(semantic: &Semantic<'_>) -> bool {
    for symbol in semantic.scoping().symbol_ids() {
        let decl = semantic.scoping().symbol_declaration(symbol);
        let AstKind::ImportSpecifier(spec) = semantic.nodes().kind(decl) else {
            continue;
        };
        if spec.import_kind.is_type()
            || !matches!(
                crate::ast::module_export_name(&spec.imported).as_ref(),
                "vi" | "vitest"
            )
        {
            continue;
        }
        let AstKind::ImportDeclaration(import) = semantic.nodes().parent_kind(decl) else {
            continue;
        };
        if import.import_kind.is_type() || crate::ast::js_literal(&import.source) != "vitest" {
            continue;
        }
        for reference in semantic.scoping().get_resolved_references(symbol) {
            if reference.is_type() {
                continue;
            }
            if !is_static_member_object(reference.node_id(), semantic) {
                return true;
            }
        }
    }
    false
}

pub(super) fn is_bypass_property(name: &str) -> bool {
    matches!(
        name,
        "mock"
            | "doMock"
            | "unmock"
            | "doUnmock"
            | "resetModules"
            | "importActual"
            | "requireActual"
    )
}

fn is_static_member_object(mut node: oxc_semantic::NodeId, semantic: &Semantic<'_>) -> bool {
    loop {
        match semantic.nodes().parent_kind(node) {
            AstKind::TSAsExpression(_)
            | AstKind::TSSatisfiesExpression(_)
            | AstKind::TSNonNullExpression(_)
            | AstKind::ParenthesizedExpression(_) => {
                node = semantic.nodes().parent_id(node);
            }
            AstKind::StaticMemberExpression(member) => {
                if !is_bypass_property(member.property.name.as_str()) {
                    return true;
                }
                return is_direct_call_callee(semantic.nodes().parent_id(node), semantic);
            }
            _ => return false,
        }
    }
}

fn is_direct_call_callee(mut node: oxc_semantic::NodeId, semantic: &Semantic<'_>) -> bool {
    loop {
        match semantic.nodes().parent_kind(node) {
            AstKind::TSAsExpression(_)
            | AstKind::TSSatisfiesExpression(_)
            | AstKind::TSNonNullExpression(_)
            | AstKind::ParenthesizedExpression(_) => {
                node = semantic.nodes().parent_id(node);
            }
            AstKind::CallExpression(call) => {
                return call.callee.span() == semantic.nodes().kind(node).span();
            }
            _ => return false,
        }
    }
}
