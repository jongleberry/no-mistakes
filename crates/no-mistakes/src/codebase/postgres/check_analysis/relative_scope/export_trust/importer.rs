//! One importer of exported literal lists. The manifest mutation scan reports
//! writes and escapes; the read check refuses whatever that scan cannot follow.

use super::reads::{only_reads, only_reads_symbol};
use crate::ast::js_literal;
use crate::codebase::rules::postgres_sql_statement_policy::manifest::mutated_bindings;
use no_mistakes_ts_facts::extract::static_import_specifier;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    CallExpression, Expression, ImportDeclarationSpecifier, ImportExpression, Program, Statement,
    TSImportEqualsDeclaration, TSModuleReference,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{Semantic, SemanticBuilder};
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

/// An exporting file and the names it exports as literal lists.
pub(super) type Exporter<'a> = (&'a PathBuf, &'a BTreeSet<String>);

/// The exporters this file may write, from one parse of it. A file that does
/// not parse refuses every one.
pub(super) fn written_by(
    path: &Path,
    source: &str,
    targets: &[Exporter<'_>],
    strings: bool,
    resolve: &impl Fn(&str, &Path) -> Option<PathBuf>,
) -> Vec<PathBuf> {
    crate::ast::with_program(path, source, |program, _| {
        // The scan builds its own semantic; ours is built last, so the ids on
        // the tree are the ones the read check looks up.
        let mutated = mutated_bindings(program);
        let semantic = SemanticBuilder::new()
            .with_build_nodes(true)
            .build(program)
            .semantic;
        targets
            .iter()
            .filter(|(target, names)| {
                let reaches = |specifier: &str| resolve(specifier, path).as_ref() == Some(*target);
                !static_edges(program, &semantic, &mutated, names, strings, &reaches)
                    || loads(program, &reaches)
            })
            .map(|(target, _)| (*target).clone())
            .collect()
    })
    .unwrap_or_else(|_| {
        targets
            .iter()
            .map(|(target, _)| (*target).clone())
            .collect()
    })
}

fn static_edges(
    program: &Program<'_>,
    semantic: &Semantic<'_>,
    mutated: &HashSet<String>,
    names: &BTreeSet<String>,
    strings: bool,
    reaches: &impl Fn(&str) -> bool,
) -> bool {
    program.body.iter().all(|statement| match statement {
        Statement::ImportDeclaration(import) => {
            if import.import_kind.is_type() || !reaches(&js_literal(&import.source)) {
                return true;
            }
            import
                .specifiers
                .iter()
                .flatten()
                .all(|specifier| match specifier {
                    ImportDeclarationSpecifier::ImportSpecifier(named) => {
                        let imported = crate::ast::module_export_name(&named.imported);
                        named.import_kind.is_type()
                            || !names.contains(imported.as_ref())
                            || (!mutated.contains(named.local.name.as_str())
                                && only_reads(semantic, &named.local, strings))
                    }
                    // A default or namespace object is not followed.
                    _ => false,
                })
        }
        Statement::ExportFromDeclaration(export) => {
            export.export_kind.is_type()
                || !reaches(&js_literal(&export.source))
                || export.specifiers.iter().all(|specifier| {
                    let local = crate::ast::module_export_name(&specifier.local);
                    specifier.export_kind.is_type() || !names.contains(local.as_ref())
                })
        }
        Statement::ExportAllDeclaration(export) => {
            export.export_kind.is_type() || !reaches(&js_literal(&export.source))
        }
        _ => true,
    })
}

/// Whether `import()`, `require` or `import x = require` reaches the exporter.
fn loads(program: &Program<'_>, reaches: &impl Fn(&str) -> bool) -> bool {
    struct Loads<'r, F> {
        reaches: &'r F,
        found: bool,
    }
    impl<F: Fn(&str) -> bool> Loads<'_, F> {
        fn note(&mut self, specifier: &Expression<'_>) {
            if let Some(specifier) = static_import_specifier(specifier) {
                self.found |= (self.reaches)(&specifier);
            }
        }
    }
    impl<'a, F: Fn(&str) -> bool> Visit<'a> for Loads<'_, F> {
        fn visit_import_expression(&mut self, expr: &ImportExpression<'a>) {
            self.note(&expr.source);
            walk::walk_import_expression(self, expr);
        }
        fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
            if unwrap_ts_wrappers(&call.callee).is_specific_id("require") {
                if let Some(first) = call.arguments.first().and_then(|a| a.as_expression()) {
                    self.note(first);
                }
            }
            walk::walk_call_expression(self, call);
        }
        fn visit_ts_import_equals_declaration(&mut self, decl: &TSImportEqualsDeclaration<'a>) {
            if let TSModuleReference::ExternalModuleReference(external) = &decl.module_reference {
                self.found |= (self.reaches)(&js_literal(&external.expression));
            }
        }
    }
    let mut loads = Loads {
        reaches,
        found: false,
    };
    loads.visit_program(program);
    loads.found
}

/// Whether the exporting module itself may write one of its lists.
pub(in super::super) fn writes_own(path: &Path, source: &str, name: &str) -> bool {
    crate::ast::with_program(path, source, |program, _| {
        let mutated = mutated_bindings(program);
        let semantic = SemanticBuilder::new()
            .with_build_nodes(true)
            .build(program)
            .semantic;
        semantic
            .scoping()
            .get_root_binding(name.into())
            .is_none_or(|symbol| {
                mutated.contains(name) || !only_reads_symbol(&semantic, symbol, true)
            })
    })
    .unwrap_or(true)
}
