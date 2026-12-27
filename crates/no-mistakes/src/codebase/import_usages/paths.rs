use super::model::ImportUsageWarning;
use super::ImportUsagesArgs;
use crate::codebase::missing_paths;
use crate::codebase::ts_source::relative_slash_path;
use anyhow::{Context, Result};
use globset::{Glob, GlobSet, GlobSetBuilder};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub(crate) fn resolve_files_with_session(
    session: &crate::codebase::analysis_session::AnalysisSession,
    args: &ImportUsagesArgs,
    root: &Path,
    cwd: &Path,
) -> Result<(Vec<PathBuf>, Vec<ImportUsageWarning>)> {
    let (mut files, warnings) = if args.files.is_empty() {
        (
            scan_files_with_session(session, root, &args.scan_roots)?,
            Vec::new(),
        )
    } else {
        resolve_named_files(args, root, cwd)?
    };
    files.sort();
    files.dedup();
    let filter = file_filter(&args.filters)?;
    if let Some(filter) = filter {
        files.retain(|path| filter.is_match(relative_slash_path(root, path)));
    }
    Ok((files, warnings))
}

fn resolve_named_files(
    args: &ImportUsagesArgs,
    root: &Path,
    cwd: &Path,
) -> Result<(Vec<PathBuf>, Vec<ImportUsageWarning>)> {
    let files: Vec<PathBuf> = args
        .files
        .iter()
        .map(|file| normalize_input_path(file, root, cwd))
        .collect();
    let base = crate::config::resolve(cwd, root);
    for file in &files {
        crate::config::require_in_root(&base, file, "input file")?;
    }
    let classified = missing_paths::classify_missing_paths(&base, files.iter().cloned(), None)?;
    if let Some((raw, _)) = args
        .files
        .iter()
        .zip(&files)
        .find(|(_, file)| classified.unknown.contains(*file))
    {
        return Err(missing_paths::not_a_file(raw));
    }
    let mut kept = Vec::new();
    let mut warnings = Vec::new();
    let mut seen_warned = HashSet::new();
    for file in files {
        if let Some(&message) = classified.warned.get(&file) {
            if seen_warned.insert(file.clone()) {
                warnings.push(ImportUsageWarning {
                    path: relative_slash_path(root, &file),
                    message: message.into(),
                });
            }
        } else {
            kept.push(file);
        }
    }
    Ok((kept, warnings))
}

pub fn roots_for_output(args: &ImportUsagesArgs, root: &Path) -> Vec<String> {
    if args.files.is_empty() && args.scan_roots.is_empty() {
        return vec![root.display().to_string()];
    }
    if args.files.is_empty() {
        return args
            .scan_roots
            .iter()
            .map(|path| path.display().to_string())
            .collect();
    }
    args.files
        .iter()
        .map(|path| path.display().to_string())
        .collect()
}

pub fn normalize_root(root: Option<&Path>, cwd: &Path) -> PathBuf {
    let root = root.unwrap_or(cwd);
    crate::codebase::ts_resolver::normalize_path(&crate::config::resolve(cwd, root))
}

fn scan_files_with_session(
    session: &crate::codebase::analysis_session::AnalysisSession,
    root: &Path,
    scan_roots: &[PathBuf],
) -> Result<Vec<PathBuf>> {
    let snapshot = session.visible_paths(root);
    if scan_roots.is_empty() {
        let visible = snapshot.paths_for(root);
        return Ok(crate::codebase::ts_source::discover_files_from_visible(
            root,
            &[],
            &visible,
        ));
    }
    let mut files = Vec::new();
    for scan_root in scan_roots {
        let abs =
            crate::codebase::ts_resolver::normalize_path(&crate::config::resolve(root, scan_root));
        crate::cli::ensure_root_directory(&abs)
            .with_context(|| format!("invalid --scan-root {}", scan_root.display()))?;
        let scan_snapshot = if abs.starts_with(root) {
            std::sync::Arc::clone(&snapshot)
        } else {
            session.visible_paths(&abs)
        };
        let visible = scan_snapshot.paths_for(&abs);
        files.extend(crate::codebase::ts_source::discover_files_from_visible(
            &abs,
            &[],
            &visible,
        ));
    }
    Ok(files)
}

fn file_filter(patterns: &[String]) -> Result<Option<GlobSet>> {
    if patterns.is_empty() {
        return Ok(None);
    }
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        let pattern = pattern
            .strip_suffix('/')
            .map(|p| format!("{p}/**"))
            .unwrap_or_else(|| pattern.clone());
        builder.add(Glob::new(&pattern)?);
    }
    Ok(Some(builder.build()?))
}

pub(crate) fn normalize_input_path(path: &Path, root: &Path, cwd: &Path) -> PathBuf {
    let base = crate::config::resolve(cwd, root);
    let path = crate::config::resolve(&base, path);
    crate::codebase::ts_resolver::normalize_path(&path)
}
