use super::*;

pub(super) fn register_value_flow_failures(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
    shared: &crate::codebase::check_facts::CheckFactMap,
    session: &AnalysisSession,
) -> Result<()> {
    let mut failures = Vec::new();
    let mut consumers = None;
    let complete_imports = forbidden_dependencies::eligible_partial_graph_plan(config).is_some();
    let files: std::collections::BTreeSet<_> = shared
        .files()
        .iter()
        .chain(shared.graph_file_universe())
        .collect();
    for file in files {
        let Some(reason) = shared
            .ts
            .get(file)
            .and_then(|facts| facts.ts.value_flow.incomplete_reason.as_ref())
        else {
            continue;
        };
        let consumers = consumers.get_or_insert_with(|| {
            configured_graph_consumers(config)
                .filter(|consumer| *consumer != FORBIDDEN_DEPENDENCIES || !complete_imports)
                .filter(|consumer| *consumer != crate::codebase::rules::TEST_CORRESPONDENCE)
                .collect::<Vec<_>>()
        });
        for &consumer in consumers.iter() {
            if consumer == postgres_sql_fragment_escape::RULE_ID {
                continue;
            }
            failures.push(CheckFailure {
                consumer: consumer.into(),
                file: Some(file.clone()),
                property: None,
                message: reason.clone(),
            });
        }
    }
    if let Some(consumers) = consumers.filter(|consumers| !consumers.is_empty()) {
        if let Some(crate::codebase::check_outcome::Prerequisite::Failed(previous)) =
            session.check_prerequisite("codebase.canonical-graph")
        {
            failures.extend(previous);
        }
        session.set_check_prerequisite(
            "codebase.canonical-graph",
            crate::codebase::check_outcome::Prerequisite::Failed(failures),
        );
        for consumer in consumers {
            if consumer != postgres_sql_fragment_escape::RULE_ID {
                session.record_application_failure_analysis_gaps(
                    root,
                    config,
                    consumer,
                    shared.graph_file_universe(),
                )?;
            }
        }
    }
    Ok(())
}
