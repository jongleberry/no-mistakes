use crate::codebase::ts_source::facts::TsFactPlan;
use crate::codebase::ts_source::module_facts::{self, ModuleRead, TypeScriptModuleFacts};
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
