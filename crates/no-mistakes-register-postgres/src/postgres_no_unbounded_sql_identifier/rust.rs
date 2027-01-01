//! Rust SQLx identifier-origin findings. Extraction has already separated
//! visible text fragments from `.bind` and `push_bind` values.
use super::{finding, CheckFactMap, RuleFinding, RULE_ID};
use crate::CheckFactMapPostgresExt as _;
use anyhow::Result;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::SqlFactContext as _;
use no_mistakes_core::codebase::check_outcome::CheckFailure;
use std::path::Path;

pub(crate) fn record_input_failures(
    root: &Path,
    config: &no_mistakes_core::config::v2::NoMistakesConfig,
    facts: &CheckFactMap,
    session: &AnalysisSession,
) -> Result<()> {
    // Execution-level incompletes are this rule's alone: they never enter the
    // shared embedded parse failures, which every rule reads by path. A file
    // syn cannot parse still fails there for every rule, as on main: those
    // shared failures only exist for configured applications, so surfacing
    // them here adds nothing when the rule is off. This entry point runs only
    // when the rule is configured, so nothing is collected otherwise.
    for failure in &facts.postgres().embedded_parse_failures {
        let application = failure.application.as_ref();
        if application.rule != RULE_ID
            || failure
                .path
                .extension()
                .is_none_or(|extension| extension != "rs")
            || super::super::selected_rule_files(
                root,
                config,
                application,
                std::slice::from_ref(&failure.path),
            )?
            .is_empty()
        {
            continue;
        }
        session.record_check_failure(CheckFailure {
            consumer: RULE_ID.to_string(),
            file: Some(failure.path.clone()),
            property: None,
            message: failure.message.clone(),
        });
    }
    let normalized = no_mistakes_core::codebase::ts_resolver::normalize_path(root);
    let root = normalized.as_path();
    let mut seen = std::collections::BTreeSet::new();
    for (_, application) in config.rule_application_entries(RULE_ID) {
        let opts: super::super::postgres_sql_cross_file::Options =
            application.try_rule_options()?;
        let opts = super::super::postgres_sql_cross_file::compile(RULE_ID, &opts)?;
        let filter = super::super::path_filter::RulePathFilter::new(root, config, application)?;
        for path in facts.graph_file_universe() {
            if path.extension().is_none_or(|extension| extension != "rs")
                || !opts.includes(&no_mistakes_core::codebase::ts_source::relative_slash_path(
                    root, path,
                ))
                || !filter.is_match(path)
            {
                continue;
            }
            let executions = facts
                .embedded_sql(path, &opts.embedded)
                .map(|sql| sql.rust_sql_executions.as_slice())
                .unwrap_or(&[]);
            for execution in executions {
                let Some(reason) = &execution.incomplete else {
                    continue;
                };
                let message = format!("line {}: {reason}", execution.line);
                if !seen.insert((path.clone(), message.clone())) {
                    continue;
                }
                session.record_check_failure(CheckFailure {
                    consumer: RULE_ID.to_string(),
                    file: Some(path.clone()),
                    property: None,
                    message,
                });
            }
        }
    }
    Ok(())
}

pub(super) fn findings(
    root: &Path,
    file: &Path,
    executions: &[no_mistakes_postgres_engine::RustSqlExecution],
) -> Vec<RuleFinding> {
    let mut out = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for execution in executions {
        if execution.identifier_origins.is_empty() {
            continue;
        }
        let Some(positions) = super::super::postgres_sql_cross_file::execution_identifier_positions(
            &execution.sql_text,
        ) else {
            continue;
        };
        for origin in &execution.identifier_origins {
            if !positions.contains(&origin.placeholder) {
                continue;
            }
            if !seen.insert((execution.line, origin.target.clone())) {
                continue;
            }
            out.push(finding(
                root,
                RULE_ID,
                file,
                execution.line,
                message(&origin.target),
                Some(origin.target.clone()),
                Some(origin.target.clone()),
            ));
        }
    }
    out
}

fn message(producer: &str) -> String {
    format!("Unbounded identifier source `{producer}` reaches a SQL identifier fragment in this Rust SQLx call without a visible runtime finite-domain validator in this analyzed construction. Match accepted values to literal identifiers and reject unknown values; type annotations are not validation. Bound `.bind` and `push_bind` values remain allowed.")
}
