use oxc_ast::ast::{
    Comment, Declaration, ExportDefaultDeclarationKind, ExportSpecifier, ImportOrExportKind,
    Program, Statement, TSNamespaceDeclarationBody,
};
use oxc_span::{GetSpan, Span};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

pub(super) fn first_executable_line(
    path: &Path,
    source: Arc<str>,
    added: &BTreeSet<u32>,
) -> Option<Option<u32>> {
    crate::ast::with_program_observed(path, source, || {}, |program, source| {
        if program.source_type.is_typescript_definition() {
            return None;
        }
        let starts = line_starts(source);
        let spans = collect_program_spans(program, &starts);
        added.iter().copied().find(|&line| {
            super::overlaps(&spans, line)
                && line_has_code(source, &starts, &program.comments, line)
        })
    })
    .ok()
}

#[cfg(test)]
pub(super) fn executable_spans(path: &Path, source: Arc<str>) -> Option<Vec<(u32, u32)>> {
    crate::ast::with_program_observed(path, source, || {}, |program, source| {
        if program.source_type.is_typescript_definition() {
            return Vec::new();
        }
        let starts = line_starts(source);
        collect_program_spans(program, &starts)
    })
    .ok()
}

fn collect_program_spans(program: &Program<'_>, line_starts: &[usize]) -> Vec<(u32, u32)> {
    let mut spans = Vec::new();
    collect_statements(&program.body, line_starts, &mut spans);
    spans
}

fn line_starts(source: &str) -> Vec<usize> {
    std::iter::once(0)
        .chain(memchr::memchr_iter(b'\n', source.as_bytes()).map(|idx| idx + 1))
        .collect()
}

fn line_has_code(source: &str, line_starts: &[usize], comments: &[Comment], line: u32) -> bool {
    let idx = (line - 1) as usize;
    let line_start = line_starts[idx];
    let line_end = line_starts.get(idx + 1).copied().unwrap_or(source.len());
    let first_comment =
        comments.partition_point(|comment| (comment.span.end as usize) <= line_start);
    let mut cursor = line_start;
    for comment in &comments[first_comment..] {
        let comment_start = comment.span.start as usize;
        if comment_start >= line_end {
            break;
        }
        if comment_start > cursor && !source[cursor..comment_start].trim().is_empty() {
            return true;
        }
        cursor = (comment.span.end as usize).min(line_end);
    }
    !source[cursor..line_end].trim().is_empty()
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
        Statement::ImportDeclaration(decl) if decl.import_kind.is_type() => {}
        Statement::ExportAllDeclaration(decl) if decl.export_kind.is_type() => {}
        Statement::ExportNamedDeclaration(decl)
            if is_type_only_local_export(decl.export_kind, &decl.specifiers) => {}
        Statement::ExportFromDeclaration(decl) if decl.export_kind.is_type() => {}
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

fn is_type_only_local_export(
    export_kind: ImportOrExportKind,
    specifiers: &[ExportSpecifier<'_>],
) -> bool {
    export_kind.is_type()
        || specifiers.is_empty()
        || specifiers.iter().all(|spec| spec.export_kind.is_type())
}

fn span_lines(line_starts: &[usize], span: Span) -> (u32, u32) {
    let start = line_starts.partition_point(|&offset| offset <= span.start as usize) as u32;
    let last = span.end.saturating_sub(1).max(span.start) as usize;
    let end = line_starts.partition_point(|&offset| offset <= last) as u32;
    (start, end)
}
