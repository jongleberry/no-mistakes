use super::RULE_ID;
use anyhow::Result;
use no_mistakes_core::codebase::dependencies::graph::DepGraph;
use std::path::PathBuf;

pub(super) fn require_reachable(
    graph: &DepGraph,
    files: impl Iterator<Item = impl AsRef<std::path::Path>>,
    session: Option<&no_mistakes_core::codebase::analysis_session::AnalysisSession>,
) -> Result<()> {
    if graph.parse_errors().next().is_none() {
        return Ok(());
    }
    let files = files
        .map(|file| file.as_ref().to_path_buf())
        .collect::<std::collections::BTreeSet<_>>();
    require_files(graph, files, session)
}

fn require_files(
    graph: &DepGraph,
    files: std::collections::BTreeSet<PathBuf>,
    session: Option<&no_mistakes_core::codebase::analysis_session::AnalysisSession>,
) -> Result<()> {
    for file in files {
        let result: Result<()> = graph.parse_error(&file).map_or(Ok(()), |error| {
            Err(
                no_mistakes_core::codebase::check_outcome::CheckInputFailure::source(
                    file.clone(),
                    error,
                )
                .into(),
            )
        });
        if let Some(session) = session {
            session.capture_check_result(RULE_ID, result)?;
        } else {
            result?;
        }
    }
    Ok(())
}
