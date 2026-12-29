//! Parse JSDoc tag payloads into dedicated JSDoc facts using `oxc`.
use super::{JsdocFacts, JsdocImportGap, JsdocSymbolImport};
use crate::codebase::dependencies::extract::{ExtractedImport, ImportKind};
use crate::codebase::ts_symbols::extract_symbols_from_program;
use oxc_ast::ast::{Statement, TSImportType, TSImportTypeQualifier};
use oxc_ast_visit::{walk, Visit};
use std::path::Path;

pub(super) struct Collector<'a> {
    pub(super) out: &'a mut JsdocFacts,
    pub(super) line: u32,
}

impl Collector<'_> {
    pub(super) fn parse_import_clause(&mut self, clause: &str) {
        let fragment = format!("import {clause}");
        if self.try_import_fragment(&fragment) {
            return;
        }
        // Tolerate `@import { A } from "./a" trailing description`.
        let arena = oxc_allocator::Allocator::default();
        let parsed = crate::ast::parse(
            Path::new("jsdoc.ts"),
            &arena,
            &fragment,
            oxc_span::SourceType::ts(),
        );
        if let Some(Statement::ImportDeclaration(decl)) = parsed.program.body.first() {
            if decl.specifiers.is_some() {
                let end = (decl.span.end as usize).min(fragment.len());
                if self.try_import_fragment(&fragment[..end]) {
                    return;
                }
                if decl.with_clause.is_none() {
                    let src_end = (decl.source.span.end as usize).min(fragment.len());
                    if self.try_import_fragment(&fragment[..src_end]) {
                        return;
                    }
                }
            }
        } else if let Some(offset) = parsed
            .diagnostics
            .first()
            .and_then(|diag| diag.labels.first())
            .map(|label| label.offset() as usize)
        {
            if offset > 0
                && offset < fragment.len()
                && fragment.is_char_boundary(offset)
                && self.try_import_fragment(&fragment[..offset])
            {
                return;
            }
        }
        self.push_gap(clause);
    }

    fn try_import_fragment(&mut self, fragment: &str) -> bool {
        let arena = oxc_allocator::Allocator::default();
        let parsed = crate::ast::parse(
            Path::new("jsdoc.ts"),
            &arena,
            fragment,
            oxc_span::SourceType::ts(),
        );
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

    pub(super) fn parse_type_expr(&mut self, inner: &str) {
        if self.try_type_fragment(&format!("type T = {inner}")) {
            return;
        }
        let normalized = super::normalize::normalize_jsdoc_type(inner);
        if self.try_type_fragment(&format!("type T = {normalized}")) {
            return;
        }
        self.push_gap(inner);
    }

    fn try_type_fragment(&mut self, fragment: &str) -> bool {
        let arena = oxc_allocator::Allocator::default();
        let parsed = crate::ast::parse(
            Path::new("jsdoc.ts"),
            &arena,
            fragment,
            oxc_span::SourceType::ts(),
        );
        if !parsed.diagnostics.is_empty() {
            return false;
        }
        let [Statement::TSTypeAliasDeclaration(alias)] = parsed.program.body.as_slice() else {
            return false;
        };
        self.visit_ts_type(&alias.type_annotation);
        true
    }

    fn push_import(&mut self, specifier: String) {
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

impl<'a> Visit<'a> for Collector<'_> {
    fn visit_ts_import_type(&mut self, import: &TSImportType<'a>) {
        let source = no_mistakes_ts_facts::ast::js_literal(&import.source).into_owned();
        self.push_import(source.clone());
        let mut qualifier = import.qualifier.as_ref();
        while let Some(TSImportTypeQualifier::QualifiedName(name)) = qualifier {
            qualifier = Some(&name.left);
        }
        let imported = match qualifier {
            Some(TSImportTypeQualifier::Identifier(id)) => id.name.as_str(),
            _ => "*",
        };
        self.out.symbol_imports.push(JsdocSymbolImport {
            source,
            imported: imported.to_owned(),
        });
        walk::walk_ts_import_type(self, import);
    }
}
