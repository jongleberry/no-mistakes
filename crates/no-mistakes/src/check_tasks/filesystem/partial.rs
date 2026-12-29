use super::{rules, NoMistakesConfig, Path, PathBuf, Result, FILESYSTEM_RULE_IDS};
use no_mistakes::codebase::rules::analysis_policy::AnalysisDiagnostics;
use rayon::prelude::*;

pub fn run(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    prepared: rules::filesystem_dispatch::PreparedFilesystemRuleInputs<'_>,
    facts: Option<&no_mistakes::codebase::check_facts::CheckFactMap>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let session = prepared
        .session
        .expect("partial dispatch requires a session");
    let mut consumers: Vec<_> = config
        .rules
        .iter()
        .filter(|rule| {
            rule.enabled
                && (FILESYSTEM_RULE_IDS.contains(&rule.rule.as_str())
                    || (rule.rule == rules::TEST_NO_LIVE_REPOSITORY_SCAN
                        && rules::test_no_live_repository_scan::has_native_application(config)))
        })
        .map(|rule| rule.rule.as_str())
        .collect();
    consumers.sort_unstable();
    consumers.dedup();
    // A skipped source is not a query site. Keep it in the shared facts so a
    // query that needs it (e.g. an imported SQL helper) still reports a gap.
    use no_mistakes::codebase::postgres::PREPARED_EMBEDDED_SQL_RULE_IDS;
    let sql_files = std::sync::LazyLock::new(|| {
        let skipped = prepared.sources.skipped_sources();
        if skipped.is_empty() {
            return std::borrow::Cow::Borrowed(files);
        }
        std::borrow::Cow::Owned(
            files
                .iter()
                .filter(|path| {
                    !skipped.contains_key(*path)
                        || !facts.is_some_and(|facts| facts.ts.contains_key(path))
                })
                .cloned()
                .collect(),
        )
    });
    if config.rule_configured(rules::github_actions_runner_policy::RULE_ID) {
        rules::github_actions_runner_policy::guard_selected_workflows(
            root,
            config,
            files,
            &prepared.sources,
        );
    }
    let run_consumer = |consumer: &&str| -> Result<Option<AnalysisDiagnostics>> {
        let application_ordinals = (*consumer == rules::TEST_NO_LIVE_REPOSITORY_SCAN).then(|| {
            config
                .rule_applications(consumer)
                .iter()
                .enumerate()
                .filter(|(_, rule)| {
                    rule.options
                        .get("language")
                        .and_then(serde_yaml::Value::as_str)
                        == Some("rust")
                })
                .map(|(index, _)| index + 1)
                .collect()
        });
        let selected = config.scoped_for_rule_execution(consumer, application_ordinals);
        let files = if PREPARED_EMBEDDED_SQL_RULE_IDS.contains(consumer)
            && !needs_inventory(consumer, &selected)
        {
            sql_files.as_ref()
        } else {
            files
        };
        let inputs = rules::filesystem_dispatch::PreparedFilesystemRuleInputs {
            dependency_graph: prepared.dependency_graph,
            session: Some(session),
            next_config_resolver: prepared.next_config_resolver,
            snapshot: prepared.snapshot,
            vitest_catalog: prepared.vitest_catalog,
            sources: prepared.sources.clone(),
            workflow_documents: prepared.workflow_documents,
            tsconfig_gate_project_inputs: prepared.tsconfig_gate_project_inputs,
            config_path: prepared.config_path,
        };
        session.capture_check_result(
            consumer,
            super::finite_sets::run(
                root,
                &selected,
                true,
                files,
                inputs,
                facts,
                defer_suppression,
            ),
        )
    };
    let mut output = AnalysisDiagnostics::default();
    let order_dup = consumers.contains(&rules::DUPLICATION)
        && consumers.contains(&rules::test_no_duplicate_bodies::RULE_ID);
    if order_dup {
        let first = rules::test_no_duplicate_bodies::RULE_ID;
        if let Some(chunk) = run_consumer(&first)? {
            output.append(chunk);
        }
        consumers.retain(|consumer| *consumer != first);
    }
    let chunks = consumers
        .par_iter()
        .map(run_consumer)
        .collect::<Result<Vec<_>>>()?;
    for chunk in chunks.into_iter().flatten() {
        output.append(chunk);
    }
    output.findings.sort();
    output.advisories.sort();
    Ok(output)
}

// These comparisons need failed scans as evidence. Removing a candidate
// would turn an unknown lock, count or allowance use into a confirmed absence.
fn needs_inventory(consumer: &str, config: &NoMistakesConfig) -> bool {
    match consumer {
        rules::POSTGRES_LOCK_INVENTORY | rules::POSTGRES_CATALOG_COUNTS => true,
        rules::POSTGRES_BOUNDED_STATEMENTS | rules::POSTGRES_LOCK_WRITTEN_ROWS_ONLY => {
            config.rule_applications(consumer).iter().any(|rule| {
                rule.options
                    .get("allow")
                    .and_then(serde_yaml::Value::as_sequence)
                    .is_some_and(|entries| !entries.is_empty())
            })
        }
        _ => false,
    }
}
