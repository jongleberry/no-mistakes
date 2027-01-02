use super::{Arc, EmbeddedSqlParseFailure, Path, PreparationError, PreparedPostgresFacts};

pub(super) fn preparation_error(error: &anyhow::Error) -> Arc<PreparationError> {
    Arc::new(PreparationError {
        message: Arc::from(format!("failed to collect PostgreSQL facts: {error}")),
        source_kind: None,
    })
}

pub(super) fn record_parse_failure(
    out: &mut PreparedPostgresFacts,
    path: &Path,
    relative: &str,
    scans: &[no_mistakes_core::codebase::postgres_analysis::scans::EmbeddedSqlRuleScan],
    message: String,
) {
    out.embedded_parse_failures.extend(
        scans
            .iter()
            .filter(|scan| scan.paths.includes(relative))
            .filter_map(|scan| scan.non_ts_application.as_ref())
            .map(|application| EmbeddedSqlParseFailure {
                application: Arc::clone(application),
                path: path.to_path_buf(),
                message: message.clone(),
            }),
    );
}
