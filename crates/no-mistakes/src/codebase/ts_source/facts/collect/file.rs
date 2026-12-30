use super::super::{TsFactContext, TsFactPlan, TsFileFacts};
use super::program::collect_file_facts_from_program_with_semantic;
use crate::codebase::dependencies::extract::is_indexable;
use no_mistakes_rule_kernel::source_access::reread_source;
use std::path::Path;
use std::sync::Arc;

pub(crate) fn collect_file_facts_from_program(
    path: &Path,
    plan: TsFactPlan,
    context: &TsFactContext,
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
    parse_error: Option<String>,
    stored_source: Option<Arc<str>>,
) -> TsFileFacts {
    collect_file_facts_from_program_with_semantic(
        path,
        plan,
        context,
        source,
        program,
        (parse_error, stored_source),
        None,
    )
}

pub(super) fn facts_from_collection_result(result: anyhow::Result<TsFileFacts>) -> TsFileFacts {
    match result {
        Ok(facts) => facts,
        // Indexable extensions are expected to have an OXC source type.
        // Reaching this branch means that allowlist and OXC support drifted.
        Err(error) => failure_facts(error.to_string()),
    }
}

pub(in crate::codebase::ts_source::facts) fn collect_file_facts_with_sources_and_session(
    session: &crate::codebase::analysis_session::AnalysisSession,
    path: &Path,
    plan: TsFactPlan,
    context: &TsFactContext,
    sources: &crate::codebase::ts_source::SourceStore,
    retain_parse: bool,
) -> Option<TsFileFacts> {
    crate::codebase::fact_panic::isolate(session, path, || {
        collect_file_facts_unchecked(session, path, plan, context, sources, retain_parse)
    })
    .unwrap_or_else(|error| {
        let mut facts = failure_facts(error);
        facts.source = plan.source.then(|| reread_source(sources, path)).flatten();
        Some(facts)
    })
}

fn collect_file_facts_unchecked(
    session: &crate::codebase::analysis_session::AnalysisSession,
    path: &Path,
    plan: TsFactPlan,
    context: &TsFactContext,
    sources: &crate::codebase::ts_source::SourceStore,
    retain_parse: bool,
) -> Option<TsFileFacts> {
    let catalog = sources.auto_imports.get();
    if catalog.is_some_and(|c| c.declaration(path)) {
        return Some(TsFileFacts {
            symbols: Some(Arc::default()),
            ..Default::default()
        });
    }
    let catalog = catalog.filter(|c| {
        (plan.needs_import_facts() || plan.module_reads)
            && c.enabled(path)
            && (is_indexable(path) || sources.auto_vue(path))
    });
    let source = match sources.read_source_path(path) {
        Ok(source) => source,
        Err(error) if sources.skipped_source(path) => {
            return Some(failure_facts(error.to_string()));
        }
        Err(error) => {
            return Some(failure_facts(format!(
                "failed to read {}: {error}",
                path.display()
            )));
        }
    };
    crate::diagnostics::hot_files::trace(
        crate::diagnostics::hot_files::FilePass::Parse,
        path,
        source.len() as u64,
        || {
            crate::diagnostics::hot_files::with_file(path, || {
                // Parse known TS/JS extensions in standard recovered mode so runner-config
                // analysis can share the same request cache. Reached component files are
                // projected to their scripts and parsed in component mode. Direct files with
                // unknown extensions use the TypeScript fallback.
                let stored_source = plan.source.then(|| Arc::clone(&source));
                let mut tags = Vec::new();
                let result = if is_indexable(path) {
                    session.with_recovered_program_status(
                        path,
                        &source,
                        |program, parsed, parse_error, panicked| {
                            let semantic = catalog.map(|_| super::semantic_for_program(program));
                            let mut facts = collect_file_facts_from_program_with_semantic(
                                path,
                                plan,
                                context,
                                parsed,
                                program,
                                (parse_error, stored_source.clone()),
                                semantic.as_ref(),
                            );
                            if let Some((catalog, built)) = catalog.zip(semantic.as_ref()) {
                                catalog.apply(path, parsed, &built.semantic, &[], &mut facts);
                            }
                            facts.fatal_parse_error = panicked;
                            facts
                        },
                    )
                } else if let Some(proj) = super::components::project_with_tags(
                    path,
                    &source,
                    plan.function_calls || plan.call_sites || plan.call_arguments,
                    catalog.map(|_| &mut tags),
                ) {
                    let projected = Arc::<str>::from(proj.text);
                    session.with_recovered_component_program(
                        path,
                        &projected,
                        proj.jsx,
                        proj.allow_return,
                        |program, parsed, parse_error| {
                            let semantic = catalog.map(|_| super::semantic_for_program(program));
                            let mut facts = collect_file_facts_from_program_with_semantic(
                                path,
                                plan,
                                context,
                                parsed,
                                program,
                                (None, stored_source),
                                semantic.as_ref(),
                            );
                            if let Some((catalog, built)) = catalog.zip(semantic.as_ref()) {
                                catalog.apply(path, parsed, &built.semantic, &tags, &mut facts);
                            }
                            facts.component_scripts = proj.scripts;
                            if facts.component_resource_gap.is_none() {
                                facts.component_resource_gap = proj.gap.or(parse_error);
                            }
                            facts
                        },
                    )
                } else {
                    session.with_recovered_typescript_program(
                        path,
                        &source,
                        |program, parsed, parse_error| {
                            collect_file_facts_from_program(
                                path,
                                plan,
                                context,
                                parsed,
                                program,
                                parse_error,
                                stored_source,
                            )
                        },
                    )
                };
                let mut facts = facts_from_collection_result(result);
                facts.source = plan.source.then_some(source);
                let facts = Some(facts);
                if !retain_parse {
                    crate::ast::evict_request_parse_cache_path(path);
                }
                facts
            })
        },
    )
}

fn failure_facts(error: String) -> TsFileFacts {
    // Preserve request-level failures and the legacy parser diagnostic channel.
    TsFileFacts {
        operational_error: Some(error.clone()),
        parse_error: Some(error),
        ..TsFileFacts::default()
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
