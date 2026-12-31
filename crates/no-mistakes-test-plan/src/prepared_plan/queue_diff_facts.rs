use crate::diff_parser::{DiffFile, DiffFileStatus};
use no_mistakes_core::codebase::dependencies::extract::is_indexable;
use no_mistakes_core::config::v2::schema::QueueFactoryRoles;
use no_mistakes_core::queue::extract::FileFacts;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

/// Queue facts visible only on the removed side of an explicit unified diff.
/// They are request-scoped inputs to the ordinary queue-edge projection, not a
/// second repository scan: only files already present in the diff are decoded.
pub(super) fn collect(
    diff_files: &[DiffFile],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    factory_names: &[String],
    roles: &QueueFactoryRoles,
) -> HashMap<PathBuf, FileFacts> {
    let mut facts = HashMap::new();
    for diff in diff_files {
        if !is_indexable(&diff.path) {
            continue;
        }
        let Some(before) = removed_source(diff, sources) else {
            continue;
        };
        if !no_mistakes_core::queue::extract_prefilter::source_may_have_queue_facts(
            &before,
            factory_names,
            roles,
        ) {
            continue;
        }
        if let Some(file_facts) = parse_file_facts(&diff.path, before.clone(), factory_names, roles)
        {
            facts.insert(diff.path.clone(), file_facts);
        }
    }
    facts
}

fn removed_source(
    diff: &DiffFile,
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
) -> Option<String> {
    match diff.status {
        DiffFileStatus::Added | DiffFileStatus::Copied => None,
        DiffFileStatus::Deleted => {
            crate::config_invalidation::apply_unified_hunks("", diff, true).ok()
        }
        DiffFileStatus::Modified | DiffFileStatus::Renamed => {
            let after = no_mistakes_rule_kernel::source_access::reread_source(sources, &diff.path)?;
            crate::config_invalidation::apply_unified_hunks(
                &after.replace("\r\n", "\n"),
                diff,
                true,
            )
            .ok()
        }
    }
}

fn parse_file_facts(
    path: &std::path::Path,
    source: String,
    factory_names: &[String],
    roles: &QueueFactoryRoles,
) -> Option<FileFacts> {
    no_mistakes_ts_facts::ast::with_recovered_program_status_observed(
        path,
        Arc::<str>::from(source),
        || {},
        |program, source, _, _| {
            no_mistakes_core::queue::extract::extract_program_with_scoping(
                path,
                source,
                program,
                factory_names,
                roles,
                false,
                None,
            )
        },
    )
    .ok()
}

pub(super) fn apply(
    collected: &crate::changed_files::ChangedFiles,
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    config: &no_mistakes_core::config::v2::NoMistakesConfig,
    prepared_graph_config: &mut no_mistakes_core::codebase::dependencies::graph::PreparedGraphConfig,
) {
    if collected.diff_files.is_empty() {
        return;
    }
    let roles = config.queue_factory_roles();
    let facts = collect(
        &collected.diff_files,
        sources,
        &config.queues.factories.queue_names(),
        &roles,
    );
    prepared_graph_config.set_queue_diff_facts(facts);
}
