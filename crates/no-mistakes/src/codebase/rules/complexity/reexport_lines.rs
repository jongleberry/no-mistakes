//! Whole lines that contain only TS/JS re-exports, type-only export lists, or exported type aliases and interfaces.
use oxc_ast::ast::{Declaration, Program, Statement};
use oxc_span::{GetSpan, Span};
use std::collections::BTreeSet;

/// True when LF line numbering cannot match LCOV coordinates safely.
pub(crate) fn has_ambiguous_line_terminators(source: &str) -> bool {
    source.contains(['\u{2028}', '\u{2029}'])
        || source
            .match_indices('\r')
            .any(|(idx, _)| source.as_bytes().get(idx + 1) != Some(&b'\n'))
}

pub(crate) fn collect(program: &Program<'_>, source: &str) -> Option<BTreeSet<u32>> {
    if has_ambiguous_line_terminators(source) {
        return None;
    }
    let starts: Vec<usize> = std::iter::once(0)
        .chain(source.match_indices('\n').map(|(idx, _)| idx + 1))
        .collect();
    let mut reexport_lines = BTreeSet::new();
    let mut other_lines = BTreeSet::new();
    for directive in &program.directives {
        mark_span(&starts, directive.span, &mut other_lines);
    }
    for stmt in &program.body {
        if matches!(stmt, Statement::EmptyStatement(_)) {
            continue;
        }
        if is_pure_specifier_reexport(stmt) {
            mark_span(&starts, stmt.span(), &mut reexport_lines);
        } else {
            mark_span(&starts, stmt.span(), &mut other_lines);
        }
    }
    reexport_lines.retain(|line| !other_lines.contains(line));
    Some(reexport_lines)
}

fn mark_span(starts: &[usize], span: Span, lines: &mut BTreeSet<u32>) {
    let start = starts.partition_point(|&offset| offset <= span.start as usize) as u32;
    let last = span.end.saturating_sub(1).max(span.start) as usize;
    let end = starts.partition_point(|&offset| offset <= last) as u32;
    for line in start..=end {
        lines.insert(line);
    }
}

fn is_pure_specifier_reexport(stmt: &Statement<'_>) -> bool {
    match stmt {
        Statement::ExportFromDeclaration(decl) => {
            decl.export_kind.is_type() || !decl.specifiers.is_empty()
        }
        Statement::ExportAllDeclaration(_) => true,
        Statement::ExportNamedDeclaration(decl) => {
            decl.export_kind.is_type()
                || (!decl.specifiers.is_empty()
                    && decl.specifiers.iter().all(|s| s.export_kind.is_type()))
        }
        Statement::ExportDeclaration(decl) => {
            matches!(
                decl.declaration,
                Declaration::TSTypeAliasDeclaration(_) | Declaration::TSInterfaceDeclaration(_)
            )
        }
        _ => false,
    }
}

#[cfg(test)]
#[path = "reexport_lines_tests.rs"]
mod tests;
