use crate::codebase::ts_source::facts::TsFactPlan;
use crate::codebase::ts_source::module_facts::{self, ModuleRead, TypeScriptModuleFacts};
use crate::fx::FxHashSet;
use std::sync::Arc;

#[derive(Default)]
pub(super) struct Reads {
    entries: Vec<ModuleRead>,
    created: FxHashSet<u32>,
    mocked: FxHashSet<u32>,
}

/// The full module facts when `full` asks for them, or when the plan records
/// module initialization and the file has `import()` selectors, and the module
/// reads when the plan asks. The full facts hold every binding and reference of
/// the file, so no other query may keep them.
pub(super) fn collect(
    program: &oxc_ast::ast::Program<'_>,
    semantic: Option<&oxc_semantic::SemanticBuilderReturn<'_>>,
    plan: TsFactPlan,
    full: bool,
    parsed: bool,
) -> (Option<Arc<TypeScriptModuleFacts>>, Reads) {
    let arguments = plan.call_arguments && parsed;
    // Barrel consumers need the names read by import(), even when the
    // request does not need the complete binding table for every file.
    let loads = plan.module_reads || plan.module_initialization;
    if !(full || loads && module_facts::may_load_module(program)) {
        return (None, Reads::default());
    }
    let facts = match semantic {
        Some(built) => module_facts::extract_selected(
            &built.semantic,
            &built.diagnostics,
            arguments,
            plan.source_facts && parsed,
        ),
        None => module_facts::extract_program(program, arguments, plan.source_facts && parsed),
    };
    let reads = if plan.module_reads {
        Reads {
            entries: facts.module_reads(),
            created: facts
                .created_requires
                .iter()
                .map(|load| load.span.start)
                .collect(),
            mocked: facts.mocked_loads.clone(),
        }
    } else {
        Reads::default()
    };
    let lazy = plan.module_initialization && !facts.dynamic_import_selectors.is_empty();
    ((full || lazy).then(|| Arc::new(facts)), reads)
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
    mut reads: Reads,
    imports: &crate::codebase::dependencies::extract::ImportFacts,
    plan: TsFactPlan,
) -> Vec<ModuleRead> {
    if plan.module_reads && !imports.namespaces.loader_reads.is_empty() {
        // Preserve precise selectors where the semantic pass recognized this
        // call. Other loads of the same specifier can read different exports.
        for &(index, start) in &imports.namespaces.loader_reads {
            if reads.created.contains(&start) {
                continue;
            }
            let import = &imports.imports[index];
            reads.entries.push(ModuleRead {
                specifier: import.specifier.clone(),
                kind: import.kind,
                names: None,
                namespace: None,
                unused_namespace: false,
                signature_names: None,
                mocked: reads.mocked.contains(&start),
            });
        }
    }
    reads.entries
}

pub(super) fn vitest_mock_plan(
    plan: TsFactPlan,
    program: &oxc_ast::ast::Program<'_>,
    semantic: Option<&oxc_semantic::SemanticBuilderReturn<'_>>,
    parsed: bool,
) -> Option<no_mistakes_ts_facts::vitest_mock_plan::VitestMockPlanFacts> {
    if !plan.vitest_mock_boundaries {
        return None;
    }
    if !parsed {
        return Some(
            no_mistakes_ts_facts::vitest_mock_plan::VitestMockPlanFacts {
                has_global_bypass: true,
                ..Default::default()
            },
        );
    }
    no_mistakes_ts_facts::vitest_mock_plan::collect(program, semantic.map(|s| &s.semantic))
}

pub(super) fn next_metadata_exports(
    plan: TsFactPlan,
    parsed: bool,
    program: &oxc_ast::ast::Program<'_>,
    source: &str,
    symbols: Option<&crate::codebase::ts_symbols::FileSymbols>,
) -> no_mistakes_playwright::next_metadata_exports::MetadataGeneratedExports {
    if plan.next_mappings && parsed {
        no_mistakes_playwright::next_metadata_exports::generated_exports(program, source, symbols)
    } else {
        Default::default()
    }
}
