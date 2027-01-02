use crate::diff_parser::{DiffFile, DiffFileStatus};
use no_mistakes_core::codebase::dependencies::extract::is_indexable;
use no_mistakes_core::codebase::ts_resolver::is_declaration_path;
use no_mistakes_core::config::v2::schema::QueueFactoryRoles;
use no_mistakes_core::queue::extract::FileFacts;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Queue facts visible only on the removed side of an explicit unified diff.
/// They are request-scoped inputs to the ordinary queue-edge projection, not a
/// second repository scan: only files already present in the diff are decoded.
pub(super) struct CollectedQueueDiffFacts {
    pub(super) facts: HashMap<PathBuf, FileFacts>,
    /// Planning warns for each incomplete reconstruction or parse. It widens
    /// renamed workers and same-path workers with no recovered registration.
    pub(super) failures: Vec<PathBuf>,
    // Key by destination so a split retains every live path.
    failed_renames: HashMap<PathBuf, PathBuf>,
}

impl CollectedQueueDiffFacts {
    fn record_failure(&mut self, diff: &DiffFile, before: &Path) {
        if diff.status == DiffFileStatus::Renamed {
            self.failed_renames
                .insert(diff.path.clone(), before.to_owned());
        }
        self.failures.push(before.to_owned());
    }
}

pub(super) fn collect(
    root: &Path,
    diff_files: &[DiffFile],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    factory_names: &[String],
    roles: &QueueFactoryRoles,
) -> CollectedQueueDiffFacts {
    let mut collected = CollectedQueueDiffFacts {
        facts: HashMap::new(),
        failures: Vec::new(),
        failed_renames: HashMap::new(),
    };
    for diff in diff_files {
        if matches!(diff.status, DiffFileStatus::Added | DiffFileStatus::Copied) {
            continue;
        }
        let preimage_path = absolute_diff_path(root, preimage_path(diff));
        if !is_indexable(&preimage_path)
            || is_declaration_path(&preimage_path)
            || diff.empty_preimage
            || (diff.status == DiffFileStatus::Modified && diff.content_unchanged)
        {
            continue;
        }
        let complete = removed_source(root, diff, sources);
        let partial = complete.is_none();
        let Some(before) = complete.or_else(|| reconstructed_removed_lines(diff)) else {
            collected.record_failure(diff, &preimage_path);
            continue;
        };
        // A processor can contain only dispatch and exports, none of the queue
        // constructor/enqueue needles. Diff inputs are already narrow, so parse
        // each indexable removed side and let the ordinary projection decide.
        let Some(parsed) = parse_file_facts(&preimage_path, before, factory_names, roles) else {
            collected.record_failure(diff, &preimage_path);
            continue;
        };
        if partial || parsed.syntax_error {
            collected.record_failure(diff, &preimage_path);
        }
        collected.facts.insert(preimage_path, parsed.facts);
    }
    collected.failures.sort();
    collected.failures.dedup();
    collected
}

fn preimage_path(diff: &DiffFile) -> &Path {
    if diff.status == DiffFileStatus::Renamed {
        diff.old_path.as_deref().unwrap_or(&diff.path)
    } else {
        &diff.path
    }
}

fn absolute_diff_path(root: &Path, path: &Path) -> PathBuf {
    no_mistakes_invocation::RepoPath::resolve_native_path(root, path)
}

fn removed_source(
    root: &Path,
    diff: &DiffFile,
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
) -> Option<String> {
    if diff.hunks.is_empty() && !diff.content_unchanged {
        return None;
    }
    match diff.status {
        DiffFileStatus::Added | DiffFileStatus::Copied => None,
        DiffFileStatus::Deleted => {
            crate::config_invalidation::apply_unified_hunks("", diff, true).ok()
        }
        DiffFileStatus::Modified | DiffFileStatus::Renamed => {
            let after_path = absolute_diff_path(root, &diff.path);
            let after =
                no_mistakes_rule_kernel::source_access::reread_source(sources, &after_path)?;
            crate::config_invalidation::apply_unified_hunks(
                &after.replace("\r\n", "\n"),
                diff,
                true,
            )
            .ok()
        }
    }
}

/// A malformed or externally generated hunk must not erase the dispatch it
/// visibly removed. The removed-plus-context fragment is incomplete, but it
/// still retains the registrations and comparisons diff consumers can prove.
fn reconstructed_removed_lines(diff: &DiffFile) -> Option<String> {
    let source = diff.removed_with_context_in_order().join("\n");
    (!source.trim().is_empty()).then_some(source)
}

struct ParsedPreimage {
    facts: FileFacts,
    syntax_error: bool,
}

fn parse_file_facts(
    path: &std::path::Path,
    source: String,
    factory_names: &[String],
    roles: &QueueFactoryRoles,
) -> Option<ParsedPreimage> {
    no_mistakes_ts_facts::ast::with_owned_request_parse_cache(|| {
        no_mistakes_ts_facts::ast::with_recovered_program_status_observed(
            path,
            Arc::<str>::from(source),
            || {},
            |program, source, syntax_error, panicked| {
                // Oxc returns an empty program on an unrecoverable error.
                if panicked {
                    return None;
                }
                let semantic = oxc_semantic::SemanticBuilder::new().build(program);
                let facts = no_mistakes_core::queue::extract::extract_program_with_scoping(
                    path,
                    source,
                    program,
                    factory_names,
                    roles,
                    false,
                    Some(semantic.semantic.scoping()),
                );
                Some(ParsedPreimage {
                    facts,
                    syntax_error: syntax_error.is_some(),
                })
            },
        )
    })
    .ok()
    .flatten()
}

pub(super) fn apply(
    root: &Path,
    collected: &crate::changed_files::ChangedFiles,
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    config: &no_mistakes_core::config::v2::NoMistakesConfig,
    prepared_graph_config: &mut no_mistakes_core::codebase::dependencies::graph::PreparedGraphConfig,
) {
    if collected.diff_files.is_empty() || !prepared_graph_config.plans_project_queues() {
        return;
    }
    let roles = config.queue_factory_roles();
    let diff_facts = collect(
        root,
        &collected.diff_files,
        sources,
        &config.queues.factories.queue_names(),
        &roles,
    );
    prepared_graph_config.set_queue_diff_facts(
        diff_facts.facts,
        diff_facts.failures,
        diff_facts.failed_renames,
    );
}

#[cfg(test)]
#[path = "queue_diff_facts/tests.rs"]
mod tests;
