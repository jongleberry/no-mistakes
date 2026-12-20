//! What one module does with other modules' exports, recorded while its program
//! is parsed, so the pass that trusts exported literal lists only joins it.

use crate::ast::{js_literal, module_export_name};
use crate::codebase::rules::postgres_sql_statement_policy::manifest::mutated_bindings;
use no_mistakes_ts_facts::extract::static_import_specifier;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    CallExpression, ImportDeclarationSpecifier, ImportExpression, Program, Statement,
    TSImportEqualsDeclaration, TSModuleReference,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{Semantic, SemanticBuilder};
use std::collections::HashSet;

#[path = "importer_evidence/reads.rs"]
mod reads;

/// An edge through which this module may write a list, or hand one on.
pub(crate) struct Hazard {
    pub(crate) specifier: String,
    /// The export reached; `None` when the whole module is.
    pub(crate) name: Option<String>,
    /// Whether it also may write a list that holds only strings.
    pub(crate) strings_too: bool,
}

/// `None` when no embedded SQL profile can ask for the evidence.
pub(crate) fn collect(program: &Program<'_>, demanded: bool) -> Option<Vec<Hazard>> {
    if !demanded {
        return None;
    }
    let mut hazards = Loads(Vec::new());
    hazards.visit_program(program);
    let mut hazards = hazards.0;
    static_edges(program, &mut hazards);
    Some(hazards)
}

fn static_edges(program: &Program<'_>, hazards: &mut Vec<Hazard>) {
    // The mutation scan and semantic model are built only for a named import.
    let named_import = program.body.iter().any(|statement| {
        matches!(statement, Statement::ImportDeclaration(import)
        if !import.import_kind.is_type()
            && import.specifiers.iter().flatten().any(|specifier| {
                matches!(specifier, ImportDeclarationSpecifier::ImportSpecifier(_))
            }))
    });
    // The scan builds its own semantic; ours is built last, so the ids on the
    // tree are the ones the read check looks up.
    let scanned: Option<(HashSet<String>, Semantic<'_>)> = named_import.then(|| {
        let mutated = mutated_bindings(program);
        let builder = SemanticBuilder::new().with_build_nodes(true);
        (mutated, builder.build(program).semantic)
    });
    for statement in &program.body {
        match statement {
            Statement::ImportDeclaration(import) if !import.import_kind.is_type() => {
                for specifier in import.specifiers.iter().flatten() {
                    let (name, strings_too) = match specifier {
                        ImportDeclarationSpecifier::ImportSpecifier(named) => {
                            let proven = |strings| {
                                named.import_kind.is_type()
                                    || scanned.as_ref().is_some_and(|(mutated, semantic)| {
                                        !mutated.contains(named.local.name.as_str())
                                            && reads::only_reads(semantic, &named.local, strings)
                                    })
                            };
                            if proven(false) {
                                continue;
                            }
                            let name = module_export_name(&named.imported).into_owned();
                            (Some(name), !proven(true))
                        }
                        // A default or namespace object is not followed.
                        _ => (None, true),
                    };
                    hazards.push(Hazard {
                        specifier: js_literal(&import.source).into_owned(),
                        name,
                        strings_too,
                    });
                }
            }
            Statement::ExportFromDeclaration(export) if !export.export_kind.is_type() => {
                for specifier in &export.specifiers {
                    if !specifier.export_kind.is_type() {
                        hazards.push(Hazard {
                            specifier: js_literal(&export.source).into_owned(),
                            name: Some(module_export_name(&specifier.local).into_owned()),
                            strings_too: true,
                        });
                    }
                }
            }
            Statement::ExportAllDeclaration(export) if !export.export_kind.is_type() => {
                hazards.push(Hazard {
                    specifier: js_literal(&export.source).into_owned(),
                    name: None,
                    strings_too: true,
                });
            }
            _ => {}
        }
    }
}

/// Whether the exporting module itself may write its list of strings `name`.
pub(crate) fn writes_own(path: &std::path::Path, source: &str, name: &str) -> bool {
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
                mutated.contains(name) || !reads::only_reads_symbol(&semantic, symbol, true)
            })
    })
    .unwrap_or(true)
}

/// `import()`, `require` and `import x = require`, anywhere in the module.
struct Loads(Vec<Hazard>);

impl Loads {
    fn note(&mut self, specifier: String) {
        self.0.push(Hazard {
            specifier,
            name: None,
            strings_too: true,
        });
    }
}

impl<'a> Visit<'a> for Loads {
    fn visit_import_expression(&mut self, expr: &ImportExpression<'a>) {
        if let Some(specifier) = static_import_specifier(&expr.source) {
            self.note(specifier);
        }
        walk::walk_import_expression(self, expr);
    }
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if unwrap_ts_wrappers(&call.callee).is_specific_id("require") {
            let first = call.arguments.first().and_then(|a| a.as_expression());
            if let Some(specifier) = first.and_then(static_import_specifier) {
                self.note(specifier);
            }
        }
        walk::walk_call_expression(self, call);
    }
    fn visit_ts_import_equals_declaration(&mut self, decl: &TSImportEqualsDeclaration<'a>) {
        if let TSModuleReference::ExternalModuleReference(external) = &decl.module_reference {
            self.note(js_literal(&external.expression).into_owned());
        }
    }
}
