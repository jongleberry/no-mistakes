use super::{resolve_input_file, Target};
use crate::codebase::ts_resolver::normalize_path;
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

pub(crate) fn resolve_target_with_config(
    file: &Path,
    root: Option<&Path>,
    tsconfig: Option<&Path>,
    config: Option<&Path>,
) -> Result<Target> {
    let session =
        crate::codebase::analysis_session::AnalysisSession::new(crate::diagnostics::current());
    let files = vec![file.to_path_buf()];
    Ok(resolve_targets_with_session(&files, root, tsconfig, config, session)?.remove(0))
}

/// Prepare a group of local-query targets under one request-owned session.
///
/// Inputs are normalized, sorted, and deduplicated before validation. This is
/// deliberately the only batch entrypoint so all target files share one
/// visible-file inventory and `SourceStore` for the duration of the request.
pub(crate) fn resolve_targets(
    files: &[PathBuf],
    root: Option<&Path>,
    tsconfig: Option<&Path>,
) -> Result<Vec<Target>> {
    resolve_targets_with_config(files, root, tsconfig, None)
}

pub(crate) fn resolve_targets_with_config(
    files: &[PathBuf],
    root: Option<&Path>,
    tsconfig: Option<&Path>,
    config: Option<&Path>,
) -> Result<Vec<Target>> {
    let session =
        crate::codebase::analysis_session::AnalysisSession::new(crate::diagnostics::current());
    resolve_targets_with_session(files, root, tsconfig, config, session)
}

pub(crate) fn resolve_input_file_checked(file: &Path, root: &Path) -> Result<PathBuf> {
    let cwd = std::env::current_dir().context("reading current directory")?;
    let abs_file = resolve_input_file(file, root, &cwd);
    anyhow::ensure!(abs_file.is_file(), "not a file: {}", file.display());
    Ok(abs_file)
}

pub(crate) fn resolve_input_files_checked(files: &[PathBuf], root: &Path) -> Result<Vec<PathBuf>> {
    anyhow::ensure!(!files.is_empty(), "at least one file is required");
    let cwd = std::env::current_dir().context("reading current directory")?;
    let mut inputs: Vec<(PathBuf, &PathBuf)> = files
        .iter()
        .map(|file| (resolve_input_file(file, root, &cwd), file))
        .collect();
    inputs.sort_by(|(left, _), (right, _)| left.cmp(right));
    inputs.dedup_by(|(left, _), (right, _)| left == right);

    // Validate the complete request before any source reads or parsing. This
    // prevents a partial report when a later input is a typo or a directory.
    for (abs_file, input) in &inputs {
        anyhow::ensure!(abs_file.is_file(), "not a file: {}", input.display());
    }

    Ok(inputs.into_iter().map(|(abs_file, _)| abs_file).collect())
}

pub(crate) fn resolve_targets_with_session(
    files: &[PathBuf],
    root: Option<&Path>,
    tsconfig: Option<&Path>,
    config: Option<&Path>,
    session: Arc<crate::codebase::analysis_session::AnalysisSession>,
) -> Result<Vec<Target>> {
    let cwd = std::env::current_dir().context("reading current directory")?;
    let root = normalize_path(&crate::cli::resolve_root(
        root.unwrap_or_else(|| Path::new(".")),
        &cwd,
    ));
    let abs_files = resolve_input_files_checked(files, &root)?;
    let dataset = session.dataset(&root);
    session.prepare_source_config(&root, config)?;
    let snapshot = dataset.visible_paths_arc();
    let sources = dataset.sources_for(&root);
    let explicit_tsconfig =
        tsconfig.map(|path| normalize_path(&crate::config::resolve(&root, path)));
    let explicit_config = config.map(|path| normalize_path(&crate::config::resolve(&root, path)));
    let visible_files = Arc::new(OnceLock::new());

    Ok(abs_files
        .into_iter()
        .map(|abs_file| Target {
            root: root.clone(),
            visible_paths: Arc::clone(&snapshot),
            abs_file,
            session: Arc::clone(&session),
            sources: Arc::clone(&sources),
            dataset: Arc::clone(&dataset),
            explicit_tsconfig: explicit_tsconfig.clone(),
            explicit_config: explicit_config.clone(),
            visible_files: Arc::clone(&visible_files),
            tsconfig: OnceLock::new(),
        })
        .collect())
}
