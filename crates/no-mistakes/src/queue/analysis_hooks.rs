use crate::codebase::check_facts::CheckFactPlan;
use crate::codebase::ts_queues::factory::{find_queue_definitions_from_program, QueueDefinition};
use crate::codebase::ts_queues::usage::extract_queue_usage_from_program;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::facts::{TsFactContext, TsFactPlan};
use crate::codebase::ts_source::SourceStore;
use crate::queue_analysis_hooks::{QueueAnalysisHooks, QueueFileFacts};
use oxc_ast::ast::Program;
use oxc_semantic::Scoping;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::extract::{extract_program_with_scoping, WaitScopes};
use super::extract_prefilter::{may_call_sender, may_define_sender, source_may_have_queue_facts};

mod waits;

pub(crate) static HOOKS: QueueAnalysisHooks = QueueAnalysisHooks {
    semantic_demand: waits::semantic_demand,
    collect,
    scope_seeds,
};

fn collect(
    program: &Program<'_>,
    path: &Path,
    source: &str,
    plan: TsFactPlan,
    context: &TsFactContext,
    (record_waits, scoping): (bool, Option<&Scoping>),
) -> QueueFileFacts {
    let queue_usage = plan
        .queue_usage
        .then(|| extract_queue_usage_from_program(program, source, scoping));
    let definitions = queue_definitions(program, path, source, plan, context);
    let queue_project = plan.queue_project.then(|| {
        no_mistakes_ts_facts::hooks::record_work("ts_facts.queue_project_files", 1);
        extract_program_with_scoping(
            path,
            source,
            program,
            &context.queue_project_factory_names,
            &context.queue_factory_roles,
            record_waits,
            scoping,
        )
    });
    QueueFileFacts {
        usage: queue_usage,
        definitions,
        project: queue_project,
    }
}

fn queue_definitions(
    program: &Program<'_>,
    path: &Path,
    source: &str,
    plan: TsFactPlan,
    context: &TsFactContext,
) -> Vec<QueueDefinition> {
    if !plan.queue_factory || !context.matches_queue_factory(path) {
        return Vec::new();
    }
    match (
        context.queue_factory_specifier.as_deref(),
        context.queue_factory_function.as_deref(),
    ) {
        (Some(factory_specifier), Some(factory_function)) => find_queue_definitions_from_program(
            program,
            source,
            factory_specifier,
            factory_function,
        ),
        _ => Vec::new(),
    }
}

fn scope_seeds(
    root: &Path,
    files: &[PathBuf],
    sources: &SourceStore,
    plan: &CheckFactPlan,
) -> BTreeSet<PathBuf> {
    let mut seeds = BTreeSet::new();
    let mut callers = Vec::new();
    let mut possible_factory = false;
    let waits = std::cell::OnceCell::new();
    for path in files {
        if !matches!(
            path.extension().and_then(|ext| ext.to_str()),
            Some("ts" | "tsx" | "js" | "jsx" | "mts" | "cts" | "mjs" | "cjs")
        ) {
            continue;
        }
        // Unreadable files are added to `seeds` so queue collection does not skip them.
        // ast-grep-ignore: no-discarded-source-read
        let Ok(source) = sources.read_source_path(path) else {
            seeds.insert(normalize_path(path));
            continue;
        };
        possible_factory = possible_factory || may_define_sender(&source);
        let caller = may_call_sender(&source);
        if (possible_factory && caller)
            || source_may_have_queue_facts(
                &source,
                &plan.queue_factory_names,
                &plan.queue_factory_roles,
            )
            || ((!plan
                .queue_factory_roles
                .enqueue_and_wait_patterns
                .is_empty()
                || source.contains('\\'))
                && waits
                    .get_or_init(|| WaitScopes::new(&plan.queue_factory_roles.wait_scopes))
                    .matches(path, root))
        {
            seeds.insert(normalize_path(path));
        } else if caller {
            callers.push(path);
        }
    }
    // Check chooses its fact families before parsing. Keep all possible
    // callers when the shared source inventory cannot rule out a factory.
    if possible_factory {
        seeds.extend(callers.into_iter().map(|path| normalize_path(path)));
    }
    seeds
}
