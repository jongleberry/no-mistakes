//! Parse JSDoc `@import` clauses directly with `oxc`.
use super::{JsdocFacts, JsdocImportGap, JsdocSymbolImport};
use crate::codebase::dependencies::extract::{ExtractedImport, ImportKind};
use crate::codebase::ts_symbols::extract_symbols_from_program;
use oxc_ast::ast::Statement;
use std::path::Path;

pub(super) struct Collector<'a> {
    pub(super) out: &'a mut JsdocFacts,
    pub(super) line: u32,
}

impl Collector<'_> {
    pub(super) fn parse_import_clause(&mut self, clause: &str) {
        let fragment = format!("import {clause}");
        if self.try_leading_import(&fragment) {
            return;
        }
        // Tolerate multi-line prose following `@import { A } from "./a"`.
        let mut prefix = fragment.as_str();
        while let Some(nl) = prefix.rfind('\n') {
            prefix = &prefix[..nl];
            if self.try_leading_import(prefix) {
                return;
            }
        }
        self.push_gap(clause);
    }

    fn try_leading_import(&mut self, fragment: &str) -> bool {
        let arena = oxc_allocator::Allocator::default();
        let parsed = parse_jsdoc_ts(&arena, fragment);
        if self.try_import_from_program(fragment, &parsed.program.body) {
            return true;
        }
        let Some(offset) = first_diag_offset(&parsed) else {
            return false;
        };
        if !(offset > 0 && offset < fragment.len() && fragment.is_char_boundary(offset)) {
            return false;
        }
        let retry_arena = oxc_allocator::Allocator::default();
        let retry = parse_jsdoc_ts(&retry_arena, &fragment[..offset]);
        self.try_import_from_program(&fragment[..offset], &retry.program.body)
    }

    fn try_import_from_program(&mut self, fragment: &str, body: &[Statement<'_>]) -> bool {
        let Some(Statement::ImportDeclaration(decl)) = body.first() else {
            return false;
        };
        if decl.specifiers.is_none() {
            return false;
        }
        let end = (decl.span.end as usize).min(fragment.len());
        if self.try_exact_import(&fragment[..end]) {
            return true;
        }
        if decl.with_clause.is_none() {
            let src_end = (decl.source.span.end as usize).min(fragment.len());
            return self.try_exact_import(&fragment[..src_end]);
        }
        false
    }

    fn try_exact_import(&mut self, fragment: &str) -> bool {
        let arena = oxc_allocator::Allocator::default();
        let parsed = parse_jsdoc_ts(&arena, fragment);
        if !parsed.diagnostics.is_empty() {
            return false;
        }
        let [Statement::ImportDeclaration(decl)] = parsed.program.body.as_slice() else {
            return false;
        };
        if decl.specifiers.is_none() {
            return false;
        }
        self.push_import(no_mistakes_ts_facts::ast::js_literal(&decl.source).into_owned());
        for name in extract_symbols_from_program(&parsed.program, fragment).imports {
            self.out.symbol_imports.push(JsdocSymbolImport {
                source: name.source,
                imported: name.imported,
            });
        }
        true
    }

    pub(super) fn push_import(&mut self, specifier: String) {
        self.out.imports.push(ExtractedImport {
            specifier,
            kind: ImportKind::Type,
            line: self.line,
            computed: false,
            function_scope: None,
            function_scope_id: None,
            side_effect_only: false,
            re_export: false,
            runtime_reachable: false,
            mixed_type_and_value: false,
        });
    }

    pub(super) fn push_gap(&mut self, text: &str) {
        self.out.gaps.push(JsdocImportGap {
            line: self.line,
            text: text.to_owned(),
        });
    }
}

pub(super) fn parse_jsdoc_ts<'a>(
    arena: &'a oxc_allocator::Allocator,
    fragment: &'a str,
) -> oxc_parser::ParserReturn<'a> {
    crate::ast::parse(
        Path::new("jsdoc.ts"),
        arena,
        fragment,
        oxc_span::SourceType::ts(),
    )
}

pub(super) fn first_diag_offset(parsed: &oxc_parser::ParserReturn<'_>) -> Option<usize> {
    parsed
        .diagnostics
        .first()
        .and_then(|diag| diag.labels.first())
        .map(|label| label.offset() as usize)
}
