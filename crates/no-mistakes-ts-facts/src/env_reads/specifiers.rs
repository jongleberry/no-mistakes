use super::EnvReads;
use oxc_ast::ast::{CallExpression, Expression, ImportExpression, TSModuleReference};
use oxc_ast::AstKind;

pub(super) fn scan_kind(kind: &AstKind<'_>, out: &mut EnvReads) {
    match kind {
        AstKind::ImportDeclaration(decl) => {
            if !decl.import_kind.is_type() {
                insert_literal(out, decl.source.value.as_str());
            }
        }
        AstKind::ExportFromDeclaration(decl) => {
            if !decl.export_kind.is_type() {
                insert_literal(out, decl.source.value.as_str());
            }
        }
        AstKind::ExportAllDeclaration(decl) => {
            if !decl.export_kind.is_type() {
                insert_literal(out, decl.source.value.as_str());
            }
        }
        AstKind::ImportExpression(import) => scan_import_expression(import, out),
        AstKind::CallExpression(call) => scan_require(call, out),
        AstKind::TSImportEqualsDeclaration(decl) => {
            if decl.import_kind.is_type() {
                return;
            }
            if let TSModuleReference::ExternalModuleReference(reference) = &decl.module_reference {
                insert_literal(out, reference.expression.value.as_str());
            }
        }
        _ => {}
    }
}

fn insert_literal(out: &mut EnvReads, value: Option<&str>) {
    match value {
        Some(value) => {
            out.specifiers.insert(value.to_string());
        }
        None => out.unbounded_import = true,
    }
}

fn scan_import_expression(import: &ImportExpression<'_>, out: &mut EnvReads) {
    match import.source.get_inner_expression() {
        Expression::StringLiteral(literal) => insert_literal(out, literal.value.as_str()),
        _ => out.unbounded_import = true,
    }
}

fn scan_require(call: &CallExpression<'_>, out: &mut EnvReads) {
    let Expression::Identifier(ident) = call.callee.get_inner_expression() else {
        return;
    };
    if ident.name != "require" {
        return;
    }
    match call.arguments.first() {
        Some(oxc_ast::ast::Argument::StringLiteral(literal)) => {
            insert_literal(out, literal.value.as_str());
        }
        _ => out.unbounded_import = true,
    }
}
