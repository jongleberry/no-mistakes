use super::{BackendRouteFact, TsFactContext};
use oxc_ast::ast::{Declaration, Program, Statement};
use std::path::Path;

pub(super) fn collect_backend_routes(
    program: &Program<'_>,
    path: &Path,
    source: &str,
    context: &TsFactContext,
    semantic: Option<&oxc_semantic::Semantic<'_>>,
) -> Vec<BackendRouteFact> {
    let mut out = Vec::new();
    for extractor in &context.backend_route_extractors {
        if !context.matches_glob(path, &extractor.glob) {
            continue;
        }
        for entry in crate::codebase::ts_routes::defs_backend::extract_backend_routes_with_methods_and_semantic(
            program,
            source,
            &extractor.register_object,
            semantic,
        ) {
            out.push(BackendRouteFact {
                register_object: extractor.register_object.clone(),
                route: entry.route,
                method: entry.method,
                line: entry.line,
                implicit_head: entry.implicit_head,
            });
        }
    }
    out
}

const NEXT_ROUTE_METHODS: &[&str] = &["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"];

/// Extracts exported HTTP verb names from a Next.js App Router `route.{ts,tsx,js,jsx}` module.
/// Returns `None` when the file is not a route module, has a bare `export *`, or exports no
/// recognized HTTP methods (so callers keep conservative links).
pub(in crate::codebase::ts_source::facts) fn extract(
    path: &Path,
    program: &Program<'_>,
) -> Option<Vec<String>> {
    if !is_next_route_file(path) {
        return None;
    }
    let mut methods = Vec::new();
    for stmt in &program.body {
        if !collect_statement_methods(stmt, &mut methods) {
            return None;
        }
    }
    methods.sort();
    methods.dedup();
    (!methods.is_empty()).then_some(methods)
}

fn is_next_route_file(path: &Path) -> bool {
    path.file_stem().and_then(|stem| stem.to_str()) == Some("route")
        && matches!(
            path.extension().and_then(|ext| ext.to_str()),
            Some("ts" | "tsx" | "js" | "jsx")
        )
}

fn collect_statement_methods(stmt: &Statement<'_>, methods: &mut Vec<String>) -> bool {
    match stmt {
        Statement::ExportAllDeclaration(export)
            if export.exported.is_none() && !export.export_kind.is_type() =>
        {
            return false;
        }
        Statement::ExportDeclaration(export) => {
            collect_declaration_methods(&export.declaration, methods);
        }
        Statement::ExportNamedDeclaration(export) if !export.export_kind.is_type() => {
            collect_specifier_methods(&export.specifiers, methods);
        }
        Statement::ExportFromDeclaration(export) if !export.export_kind.is_type() => {
            collect_specifier_methods(&export.specifiers, methods);
        }
        _ => {}
    }
    true
}

fn collect_declaration_methods(decl: &Declaration<'_>, methods: &mut Vec<String>) {
    match decl {
        Declaration::FunctionDeclaration(func) => {
            if let Some(id) = &func.id {
                push_method(methods, id.name.as_str());
            }
        }
        Declaration::VariableDeclaration(var_decl) => {
            for declarator in &var_decl.declarations {
                for id in declarator.id.get_binding_identifiers() {
                    push_method(methods, id.name.as_str());
                }
            }
        }
        _ => {}
    }
}

fn collect_specifier_methods(
    specifiers: &[oxc_ast::ast::ExportSpecifier<'_>],
    methods: &mut Vec<String>,
) {
    for spec in specifiers {
        if !spec.export_kind.is_type() {
            let name = no_mistakes_ts_facts::ast::module_export_name(&spec.exported);
            push_method(methods, name.as_ref());
        }
    }
}

fn push_method(out: &mut Vec<String>, name: &str) {
    if NEXT_ROUTE_METHODS.contains(&name) {
        out.push(name.to_string());
    }
}
