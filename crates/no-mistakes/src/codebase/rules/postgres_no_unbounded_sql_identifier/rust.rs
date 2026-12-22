//! Rust SQLx identifier-origin findings. Extraction has already separated
//! visible text fragments from `.bind` and `push_bind` values.
use super::{finding, CheckFactMap, RuleFinding, RULE_ID};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_outcome::CheckFailure;
use anyhow::Result;
use std::path::Path;

pub(crate) fn record_input_failures(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
    facts: &CheckFactMap,
    session: &AnalysisSession,
) -> Result<()> {
    for failure in &facts.postgres().embedded_parse_failures {
        let application = failure.application.as_ref();
        if application.rule != RULE_ID
            || failure.path.extension().is_none_or(|extension| extension != "rs")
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
