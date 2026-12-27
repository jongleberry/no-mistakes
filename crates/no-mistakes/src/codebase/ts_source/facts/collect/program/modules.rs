use crate::codebase::ts_source::facts::TsFactPlan;
use crate::codebase::ts_source::module_facts::{self, ModuleRead, TypeScriptModuleFacts};
use crate::fx::FxHashSet;
use std::sync::Arc;

/// The full module facts when `full` asks for them, and the module reads when
/// the plan does. The full facts hold every binding and reference of the file,
/// so a query that only needs the reads must not keep them.
pub(super) fn collect(
    program: &oxc_ast::ast::Program<'_>,
    semantic: Option<&oxc_semantic::SemanticBuilderReturn<'_>>,
    plan: TsFactPlan,
    full: bool,
    parsed: bool,
) -> (Option<Arc<TypeScriptModuleFacts>>, Vec<ModuleRead>) {
    let arguments = plan.call_arguments && parsed;
    let facts = full.then(|| {
        Arc::new(match semantic {
            Some(built) => {
                module_facts::extract_from_semantic(&built.semantic, &built.diagnostics, arguments)
            }
            None => module_facts::extract_with_arguments(program, arguments),
        })
    });
    let reads = match &facts {
        _ if !plan.module_reads => Vec::new(),
        Some(facts) => facts.module_reads(),
        None => module_facts::module_reads(program, semantic),
    };
    (facts, reads)
}

/// The receiver writes that forward to an import, taken from the module facts
/// when they were collected, so that the file is not walked again.
pub(super) fn forwarders(
    facts: Option<&TypeScriptModuleFacts>,
    program: &oxc_ast::ast::Program<'_>,
    semantic: Option<&oxc_semantic::SemanticBuilderReturn<'_>>,
) -> Arc<FxHashSet<u32>> {
    match (facts, semantic) {
        (Some(facts), _) => Arc::clone(&facts.transparent_receiver_writes),
        (None, Some(built)) => Arc::new(module_facts::arguments::transparent_receiver_writes(
            &built.semantic,
        )),
        (None, None) => module_facts::arguments::transparent_receiver_writes_from_program(program),
    }
}

pub(super) fn with_loader_reads(
    mut reads: Vec<ModuleRead>,
    imports: &crate::codebase::dependencies::extract::ImportFacts,
    plan: TsFactPlan,
) -> Vec<ModuleRead> {
    if plan.module_reads {
        for &index in &imports.namespaces.loader_reads {
            let import = &imports.imports[index];
            reads.push(ModuleRead {
                specifier: import.specifier.clone(),
                kind: import.kind,
                names: None,
                namespace: None,
                unused_namespace: false,
                mocked: false,
            });
        }
    }
    reads
}
