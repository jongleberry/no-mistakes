use super::{mapper, modules};
use crate::codebase::dependencies::extract::{extract_import_facts_with_forwarders, ImportFacts};
use crate::codebase::ts_source::facts::{TsFactContext, TsFactPlan};
use std::path::Path;

pub(super) fn collect(
    program: &oxc_ast::ast::Program<'_>,
    source: &str,
    plan: TsFactPlan,
    (context, path): (&TsFactContext, &Path),
    semantic: Option<&oxc_semantic::SemanticBuilderReturn<'_>>,
    module_bindings: Option<&no_mistakes_ts_facts::module_facts::TypeScriptModuleFacts>,
    mapper_bindings_needed: bool,
) -> ImportFacts {
    if !plan.needs_import_facts() {
        return Default::default();
    }
    let forwarders = modules::forwarders(module_bindings, program, semantic);
    crate::diagnostics::hot_files::with_file(path, || {
        let mut facts = extract_import_facts_with_forwarders(
            program,
            source,
            plan,
            (context, path),
            forwarders,
            mapper::binding_spans(semantic, mapper_bindings_needed),
        );
        no_mistakes_postgres_engine::query_annotation::mark_member_tags(
            program,
            &mut facts.value_flow,
        );
        facts
    })
}
