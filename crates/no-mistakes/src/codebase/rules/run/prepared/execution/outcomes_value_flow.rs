use super::{
    configured_graph_consumers, forbidden_dependencies, postgres_sql_fragment_escape,
    AnalysisSession, CheckFailure, Path, Result, FORBIDDEN_DEPENDENCIES,
};

pub(super) fn register_value_flow_failures(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
    shared: &crate::codebase::check_facts::CheckFactMap,
    session: &AnalysisSession,
) -> Result<()> {
    let mut exhausted = Vec::new();
    let complete_imports = forbidden_dependencies::eligible_partial_graph_plan(config).is_some();
    let files: std::collections::BTreeSet<_> = shared
        .files()
        .iter()
        .chain(shared.graph_file_universe())
        .collect();
    // A sibling report can require full extraction even for files excluded from check.
    let excluded: std::collections::BTreeSet<_> = config
        .value_flow_exclude
        .iter()
        .map(|path| crate::invocation::RepoPath::resolve_os_path(root, path))
        .collect();
    for file in files {
        let Some(reason) = shared.ts.get(file).and_then(|facts| {
            if excluded.contains(file) {
                Some(crate::codebase::dependencies::extract::VALUE_FLOW_EXCLUDED)
            } else {
                facts.ts.value_flow.incomplete_reason.as_deref()
            }
        }) else {
            continue;
        };
        exhausted.push((file, reason));
    }
    if exhausted.is_empty() {
        return Ok(());
    }
    let mut failures = Vec::new();
    let mut blocked = false;
    for consumer in configured_graph_consumers(config)
        .filter(|consumer| *consumer != FORBIDDEN_DEPENDENCIES || !complete_imports)
        .filter(|consumer| *consumer != crate::codebase::rules::TEST_CORRESPONDENCE)
    {
        blocked = true;
        if consumer == postgres_sql_fragment_escape::RULE_ID {
            continue;
        }
        let start = failures.len();
        for &(file, reason) in &exhausted {
            failures.push(CheckFailure {
                consumer: consumer.into(),
                file: Some(file.clone()),
                property: None,
                message: reason.to_owned(),
            });
        }
        session.record_application_failure_analysis_gaps(
            root,
            config,
            &failures[start..],
            shared.graph_file_universe(),
        )?;
    }
    if blocked {
        if let Some(crate::codebase::check_outcome::Prerequisite::Failed(previous)) =
            session.check_prerequisite("codebase.canonical-graph")
        {
            failures.extend(previous);
        }
        session.set_check_prerequisite(
            "codebase.canonical-graph",
            crate::codebase::check_outcome::Prerequisite::Failed(failures),
        );
    }
    Ok(())
}
