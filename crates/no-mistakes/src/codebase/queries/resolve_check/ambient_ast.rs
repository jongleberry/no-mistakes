//! Extract and cache ambient `declare module` names and leading triple-slash
//! references from parsed TypeScript ASTs.
use super::super::refs::{parse_triple_slash_ref, TripleSlashRef};
use crate::codebase::ts_resolver::{is_declaration_path, normalize_path};
use dashmap::DashMap;
use oxc_ast::ast::{Declaration, Program, Statement, TSModuleReference};
use oxc_span::GetSpan;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

#[derive(Clone)]
pub(super) struct ParsedAmbientFile {
    has_module_syntax: bool,
    declared_modules: Vec<String>,
    pub(super) triple_refs: Vec<TripleSlashRef>,
}

impl ParsedAmbientFile {
    pub(super) fn ambient_names(&self, path: &Path, module_detection_force: bool) -> &[String] {
        if self.has_module_syntax || is_forced_module(path, module_detection_force) {
            &[]
        } else {
            &self.declared_modules
        }
    }
}

#[derive(Default)]
pub(in super::super) struct AmbientFileCache {
    files: DashMap<PathBuf, Arc<OnceLock<Option<ParsedAmbientFile>>>>,
    #[cfg(test)]
    parse_count: std::sync::atomic::AtomicUsize,
}

impl AmbientFileCache {
    #[cfg(test)]
    pub(in super::super) fn parse_count(&self) -> usize {
        self.parse_count.load(std::sync::atomic::Ordering::SeqCst)
    }

    pub(super) fn parse_once(&self, path: &Path, source: &str) -> Option<ParsedAmbientFile> {
        let key = std::fs::canonicalize(path).unwrap_or_else(|_| normalize_path(path));
        let slot = Arc::clone(
            self.files
                .entry(key)
                .or_insert_with(|| Arc::new(OnceLock::new()))
                .value(),
        );
        slot.get_or_init(|| {
            #[cfg(test)]
            self.parse_count
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            no_mistakes_ts_facts::ast::with_program(path, source, |program, _| {
                collect_file_ambient_info(program)
            })
            .ok()
        })
        .clone()
    }
}

fn is_forced_module(path: &Path, module_detection_force: bool) -> bool {
    if is_declaration_path(path) {
        return false;
    }
    module_detection_force
        || path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("mts") || ext.eq_ignore_ascii_case("cts"))
}

fn collect_file_ambient_info(program: &Program<'_>) -> ParsedAmbientFile {
    let first_stmt = program.body.first().map_or(u32::MAX, |s| s.span().start);
    let triple_refs = program
        .comments
        .iter()
        .take_while(|comment| comment.span.end <= first_stmt)
        .filter(|comment| comment.is_line())
        .filter_map(|comment| {
            parse_triple_slash_ref(comment.content_span().source_text(program.source_text))
        })
        .collect();
    let has_module_syntax = program.body.iter().any(|statement| match statement {
        Statement::TSImportEqualsDeclaration(import) => matches!(
            &import.module_reference,
            TSModuleReference::ExternalModuleReference(_)
        ),
        other => matches!(
            other,
            Statement::ImportDeclaration(_)
                | Statement::ExportDeclaration(_)
                | Statement::ExportNamedDeclaration(_)
                | Statement::ExportAllDeclaration(_)
                | Statement::ExportFromDeclaration(_)
                | Statement::ExportDefaultDeclaration(_)
                | Statement::TSExportAssignment(_)
        ),
    });
    let declared_modules = program
        .body
        .iter()
        .filter_map(|statement| match statement.as_declaration() {
            Some(Declaration::TSExternalModuleDeclaration(module)) if module.declare => {
                Some(no_mistakes_ts_facts::ast::js_literal(&module.id).into_owned())
            }
            _ => None,
        })
        .collect();
    ParsedAmbientFile {
        has_module_syntax,
        declared_modules,
        triple_refs,
    }
}
