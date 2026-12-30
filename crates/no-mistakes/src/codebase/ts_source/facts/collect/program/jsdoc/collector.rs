//! Parse JSDoc `@import` clauses directly with `oxc`.
use super::{JsdocFacts, JsdocImportGap, JsdocSymbolImport};
use crate::codebase::dependencies::extract::{ExtractedImport, ImportKind};
use crate::codebase::ts_symbols::extract_symbols_from_program;
use oxc_ast::ast::{Program, Statement};
use std::path::Path;

pub(super) struct Collector<'a> {
    pub(super) out: &'a mut JsdocFacts,
    pub(super) line: u32,
    pub(super) bindings: Vec<super::namespace::ImportedBinding>,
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
        let first_diag = with_jsdoc_ts(fragment, |program, first_diag, _| {
            if self.try_import_from_program(fragment, &program.body) {
                Ok(())
            } else {
                Err(first_diag)
            }
        });
        let Err(Some(offset)) = first_diag else {
            return first_diag.is_ok();
        };
        if !(offset > 0 && offset < fragment.len() && fragment.is_char_boundary(offset)) {
            return false;
        }
        with_jsdoc_ts(&fragment[..offset], |program, _, _| {
            self.try_import_from_program(&fragment[..offset], &program.body)
        })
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
        with_jsdoc_ts(fragment, |program, _, ok| {
            if !ok {
                return false;
            }
            let [Statement::ImportDeclaration(decl)] = program.body.as_slice() else {
                return false;
            };
            if decl.specifiers.is_none() {
                return false;
            }
            self.push_import(no_mistakes_ts_facts::ast::js_literal(&decl.source).into_owned());
            for name in extract_symbols_from_program(program, fragment).imports {
                let is_namespace = name.imported == "*";
                let index = self.out.symbol_imports.len();
                self.out.symbol_imports.push(JsdocSymbolImport {
                    source: name.source,
                    imported: name.imported,
                    members: is_namespace.then(Vec::new),
                    used_in_jsdoc: false,
                });
                self.bindings.push(super::namespace::ImportedBinding {
                    index,
                    local: name.local,
                    is_namespace,
                });
            }
            true
        })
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

pub(super) fn with_jsdoc_ts<T>(
    fragment: &str,
    f: impl for<'a> FnOnce(&Program<'a>, Option<usize>, bool) -> T,
) -> T {
    let arena = oxc_allocator::Allocator::default();
    let parsed = crate::ast::parse(
        Path::new("jsdoc.ts"),
        &arena,
        fragment,
        oxc_span::SourceType::ts(),
    );
    let first_diag = parsed
        .diagnostics
        .first()
        .and_then(|diag| diag.labels.first())
        .map(|label| label.offset() as usize);
    f(&parsed.program, first_diag, parsed.diagnostics.is_empty())
}
