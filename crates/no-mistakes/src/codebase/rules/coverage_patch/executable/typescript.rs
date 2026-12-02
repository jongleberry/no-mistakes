use oxc_ast::ast::{
    Declaration, ExportDefaultDeclarationKind, ExportSpecifier, ImportDeclaration,
    ImportDeclarationSpecifier, ImportOrExportKind, Statement, TSNamespaceDeclarationBody,
};
use oxc_span::{GetSpan, Span};
use std::path::Path;
use std::sync::Arc;

pub(super) fn executable_spans(path: &Path, source: Arc<str>) -> Option<Vec<(u32, u32)>> {
    crate::ast::with_program_observed(path, source, || {}, |program, source| {
        if program.source_type.is_typescript_definition() {
            return Vec::new();
        }
        let line_starts: Vec<usize> = std::iter::once(0)
            .chain(memchr::memchr_iter(b'\n', source.as_bytes()).map(|idx| idx + 1))
            .collect();
        let mut spans = Vec::new();
        collect_statements(&program.body, &line_starts, &mut spans);
        spans
    })
    .ok()
}

fn collect_statements(
    statements: &[Statement<'_>],
    line_starts: &[usize],
    spans: &mut Vec<(u32, u32)>,
) {
    for stmt in statements {
        collect_statement(stmt, line_starts, spans);
    }
}

fn collect_statement(stmt: &Statement<'_>, line_starts: &[usize], spans: &mut Vec<(u32, u32)>) {
    if let Some(decl) = stmt.as_declaration() {
        collect_declaration(decl, stmt.span(), line_starts, spans);
        return;
    }
    match stmt {
        Statement::EmptyStatement(_) | Statement::TSNamespaceExportDeclaration(_) => {}
        Statement::ImportDeclaration(decl) if is_type_only_import(decl) => {}
        Statement::ExportAllDeclaration(decl) if decl.export_kind.is_type() => {}
        Statement::ExportNamedDeclaration(decl)
            if is_type_only_export(decl.export_kind, &decl.specifiers, true) => {}
        Statement::ExportFromDeclaration(decl)
            if is_type_only_export(decl.export_kind, &decl.specifiers, false) => {}
        Statement::ExportDefaultDeclaration(decl)
            if is_non_executable_default(&decl.declaration) => {}
        Statement::ExportDeclaration(decl) => {
            collect_declaration(&decl.declaration, decl.span, line_starts, spans);
        }
        _ => spans.push(span_lines(line_starts, stmt.span())),
    }
}

fn collect_declaration(
    decl: &Declaration<'_>,
    outer_span: Span,
    line_starts: &[usize],
    spans: &mut Vec<(u32, u32)>,
) {
    match decl {
        Declaration::TSTypeAliasDeclaration(_)
        | Declaration::TSInterfaceDeclaration(_)
        | Declaration::TSGlobalDeclaration(_) => {}
        Declaration::TSExternalModuleDeclaration(module) if module.declare => {}
        Declaration::TSNamespaceDeclaration(namespace) => {
            if !namespace.declare {
                let before = spans.len();
                let header_end = collect_namespace_body(&namespace.body, line_starts, spans);
                if spans.len() > before {
                    spans.insert(
                        before,
                        span_lines(line_starts, Span::new(outer_span.start, header_end)),
                    );
                }
            }
        }
        Declaration::FunctionDeclaration(func) if func.declare || func.body.is_none() => {}
        Declaration::ClassDeclaration(class) if class.declare => {}
        Declaration::VariableDeclaration(var) if var.declare => {}
        Declaration::TSEnumDeclaration(enm) if enm.declare => {}
        Declaration::TSImportEqualsDeclaration(import) if import.import_kind.is_type() => {}
        _ => spans.push(span_lines(line_starts, outer_span)),
    }
}

fn collect_namespace_body(
    body: &TSNamespaceDeclarationBody<'_>,
    line_starts: &[usize],
    spans: &mut Vec<(u32, u32)>,
) -> u32 {
    match body {
        TSNamespaceDeclarationBody::TSNamespaceDeclaration(nested) => {
            collect_namespace_body(&nested.body, line_starts, spans)
        }
        TSNamespaceDeclarationBody::TSModuleBlock(block) => {
            collect_statements(&block.body, line_starts, spans);
            block.span.start
        }
    }
}

fn is_non_executable_default(decl: &ExportDefaultDeclarationKind<'_>) -> bool {
    match decl {
        ExportDefaultDeclarationKind::TSInterfaceDeclaration(_) => true,
        ExportDefaultDeclarationKind::FunctionDeclaration(func) => func.body.is_none(),
        _ => false,
    }
}

fn is_type_only_import(decl: &ImportDeclaration<'_>) -> bool {
    decl.import_kind.is_type()
        || decl.specifiers.as_ref().is_some_and(|specifiers| {
            !specifiers.is_empty()
                && specifiers.iter().all(|spec| {
                    matches!(
                        spec,
                        ImportDeclarationSpecifier::ImportSpecifier(named)
                            if named.import_kind.is_type()
                    )
                })
        })
}

fn is_type_only_export(
    export_kind: ImportOrExportKind,
    specifiers: &[ExportSpecifier<'_>],
    allow_empty: bool,
) -> bool {
    export_kind.is_type()
        || (allow_empty && specifiers.is_empty())
        || (!specifiers.is_empty() && specifiers.iter().all(|spec| spec.export_kind.is_type()))
}

fn span_lines(line_starts: &[usize], span: Span) -> (u32, u32) {
    let start = line_starts.partition_point(|&offset| offset <= span.start as usize) as u32;
    let last = span.end.saturating_sub(1).max(span.start) as usize;
    let end = line_starts.partition_point(|&offset| offset <= last) as u32;
    (start, end)
}
