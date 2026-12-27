//! What one module does with other modules' exports, recorded while its program
//! is parsed, so the pass that trusts exported literal lists only joins it.

use crate::ast::{js_literal, module_export_name};
use crate::codebase::rules::postgres_sql_statement_policy::manifest::mutated_bindings;
use no_mistakes_postgres_engine::embedded::ModuleLiterals;
use no_mistakes_ts_facts::extract::static_import_specifier;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    CallExpression, ImportDeclarationSpecifier, ImportExpression, Program, Statement,
    TSImportEqualsDeclaration, TSModuleReference,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{Semantic, SemanticBuilder};
use std::collections::HashSet;

#[path = "importer_evidence/observed.rs"]
mod observed;
#[path = "importer_evidence/reads.rs"]
mod reads;

/// An edge through which this module may write a list, or hand one on.
pub(crate) struct Hazard {
    pub(crate) specifier: String,
    /// The export reached; `None` when the whole module is.
    pub(crate) name: Option<String>,
    /// Whether it also may write a list that holds only strings.
    pub(crate) strings_too: bool,
    pub(crate) observed: bool,
    /// The name an `export { .. } from` re-exports it as.
    pub(crate) forwards_as: Option<String>,
}

/// What the joins after the fact pass need from one module.
pub(crate) struct Evidence {
    pub(crate) hazards: Vec<Hazard>,
    /// What an importer may expand from this module.
    pub(crate) literals: ModuleLiterals,
}

/// `None` when no embedded SQL profile can ask for the evidence.
pub(crate) fn collect(program: &Program<'_>, source: &str, demanded: bool) -> Option<Evidence> {
    if !demanded {
        return None;
    }
    let mut hazards = Loads(Vec::new());
    hazards.visit_program(program);
    let mut hazards = hazards.0;
    static_edges(program, &mut hazards);
    let mut literals = ModuleLiterals::collect(program, source);
    drop_own_written(program, &mut literals);
    Some(Evidence { hazards, literals })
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
                    let (name, strings_too, observed) =
                        match specifier {
                            ImportDeclarationSpecifier::ImportSpecifier(named) => {
                                let proven = |strings| {
                                    named.import_kind.is_type()
                                        || scanned.as_ref().is_some_and(|(mutated, semantic)| {
                                            named.local.symbol_id.get().is_some_and(|id| {
                                                reads::only_reads_symbol(
                                                    semantic,
                                                    id,
                                                    strings,
                                                    mutated.contains(named.local.name.as_str()),
                                                )
                                            })
                                        })
                                };
                                if proven(false)
                                    || scanned.as_ref().is_some_and(|(_, semantic)| {
                                        named.local.symbol_id.get().is_some_and(|id| {
                                            reads::lookup::calls_only(semantic, id)
                                        })
                                    })
                                {
                                    continue;
                                }
                                let name = module_export_name(&named.imported).into_owned();
                                let observed = scanned.as_ref().is_some_and(|(_, semantic)| {
                                    observed::only_observed(semantic, &named.local)
                                });
                                (Some(name), !proven(true), observed)
                            }
                            // A default or namespace object is not followed.
                            _ => (None, true, false),
                        };
                    hazards.push(Hazard {
                        specifier: js_literal(&import.source).into_owned(),
                        name,
                        strings_too,
                        observed,
                        forwards_as: None,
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
                            observed: false,
                            forwards_as: Some(module_export_name(&specifier.exported).into_owned()),
                        });
                    }
                }
            }
            Statement::ExportAllDeclaration(export) if !export.export_kind.is_type() => {
                hazards.push(Hazard {
                    specifier: js_literal(&export.source).into_owned(),
                    name: None,
                    strings_too: true,
                    observed: false,
                    forwards_as: None,
                });
            }
            _ => {}
        }
    }
}

/// Drop the runtime literal lists this module may write itself.
fn drop_own_written(program: &Program<'_>, literals: &mut ModuleLiterals) {
    if !literals.has_runtime_lists() {
        return;
    }
    let mutated = mutated_bindings(program);
    let builder = SemanticBuilder::new().with_build_nodes(true);
    let semantic = builder.build(program).semantic;
    let lookups = reads::lookup::collect(program, &semantic, literals);
    let keep = |name: &str, strings: bool| {
        let symbol = semantic.scoping().get_root_binding(name.into());
        symbol.is_some_and(|symbol| {
            reads::lookup::safe_record(&semantic, symbol, &lookups)
                || reads::only_reads_symbol(&semantic, symbol, strings, mutated.contains(name))
        })
    };
    literals.retain_runtime_lists(|name| keep(name, true), |name| keep(name, false));
}

/// `import()`, `require` and `import x = require`, anywhere in the module.
struct Loads(Vec<Hazard>);

impl Loads {
    fn note(&mut self, specifier: String) {
        self.0.push(Hazard {
            specifier,
            name: None,
            strings_too: true,
            observed: false,
            forwards_as: None,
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
