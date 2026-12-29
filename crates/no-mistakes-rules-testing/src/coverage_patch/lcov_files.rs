use super::RULE_ID;
use anyhow::{bail, Context, Result};
use globset::GlobBuilder;
use ignore::WalkBuilder;
use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::baseline::relative_glob_path;
use no_mistakes_rule_kernel::lcov_providers::has_glob_meta;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

fn try_existing_literal(
    root: &Path,
    canonical_root: &Path,
    entry: &str,
) -> Result<Option<PathBuf>> {
    let candidate = RepoPath::resolve_os_path(root, entry);
    if candidate.symlink_metadata().is_err() {
        return Ok(None);
    }
    match candidate.canonicalize() {
        Ok(canonical) if !canonical.starts_with(canonical_root) => {
            bail!("{RULE_ID}: LCOV report {entry} is missing or outside the repository");
        }
        Ok(canonical) if canonical.is_file() => Ok(Some(canonical)),
        Ok(_) => Ok(None),
        Err(_) => bail!("{RULE_ID}: LCOV report {entry} is missing or outside the repository"),
    }
}

pub fn resolve_lcov_files(
    root: &Path,
    canonical_root: &Path,
    entries: &[String],
) -> Result<Vec<(String, PathBuf)>> {
    let mut resolved = Vec::new();
    for entry in entries {
        if let Some(path) = try_existing_literal(root, canonical_root, entry)? {
            resolved.push((relative_slash_path(root, Path::new(entry)), path));
            continue;
        }
        if !has_glob_meta(entry) {
            bail!("{RULE_ID}: LCOV report {entry} is missing or outside the repository");
        }
        expand_glob_entry(root, canonical_root, entry, &mut resolved)?;
    }
    resolved.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let mut seen = HashSet::new();
    resolved.retain(|(_, canonical)| seen.insert(canonical.clone()));
    Ok(resolved)
}

fn expand_glob_entry(
    root: &Path,
    canonical_root: &Path,
    entry: &str,
    out: &mut Vec<(String, PathBuf)>,
) -> Result<()> {
    let pattern = relative_glob_path(RULE_ID, "options.lcovFiles", entry)?;
    let matcher = GlobBuilder::new(&pattern)
        .literal_separator(true)
        .build()
        .with_context(|| format!("{RULE_ID} options.lcovFiles contains invalid glob `{entry}`"))?
        .compile_matcher();
    let parts: Vec<&str> = pattern.split('/').collect();
    let split_idx = parts
        .iter()
        .position(|part| has_glob_meta(part))
        .unwrap_or(parts.len());
    let static_parts = &parts[..split_idx];
    let remaining = &parts[split_idx..];
    let base_dir = if static_parts.is_empty() {
        root.to_path_buf()
    } else {
        RepoPath::resolve_os_path(root, &static_parts.join("/"))
    };
    let canonical_base = match base_dir.canonicalize() {
        Ok(path) if !path.starts_with(canonical_root) => {
            bail!("{RULE_ID}: LCOV report {entry} is missing or outside the repository");
        }
        Ok(path) if !path.is_dir() => {
            bail!("{RULE_ID}: LCOV report glob {entry} matched no files");
        }
        Ok(path) => path,
        Err(_) => bail!("{RULE_ID}: LCOV report glob {entry} matched no files"),
    };

    let skip_git = !parts.contains(&".git");
    let mut walk = WalkBuilder::new(&canonical_base);
    walk.standard_filters(false)
        .follow_links(false)
        .filter_entry(move |dirent| {
            !(skip_git
                && dirent.depth() > 0
                && dirent.file_type().is_some_and(|ft| ft.is_dir())
                && dirent.file_name() == ".git")
        });
    if !remaining
        .iter()
        .any(|part| part.contains("**") || part.contains('{'))
    {
        walk.max_depth(Some(remaining.len()));
    }

    let mut match_count = 0usize;
    let mut nonempty_matched = 0usize;
    for result in walk.build() {
        let dirent =
            result.with_context(|| format!("{RULE_ID}: traverse LCOV report glob {entry}"))?;
        if dirent.depth() == 0 {
            continue;
        }
        let Ok(suffix) = RepoPath::from_os_path(&canonical_base, dirent.path()) else {
            continue;
        };
        let rel = join_rel(static_parts, suffix.as_str());
        if !matcher.is_match(&rel) {
            continue;
        }
        if dirent.file_type().is_some_and(|ft| ft.is_dir()) {
            continue;
        }
        match dirent.path().canonicalize() {
            Ok(canonical) if !canonical.starts_with(canonical_root) => {
                bail!("{RULE_ID}: LCOV report {rel} is outside the repository");
            }
            Ok(canonical) if canonical.is_file() => {
                let len = canonical
                    .metadata()
                    .with_context(|| format!("{RULE_ID}: stat LCOV report {rel}"))?
                    .len();
                match_count += 1;
                if len > 0 {
                    nonempty_matched += 1;
                }
                out.push((rel, canonical));
            }
            Ok(_) => {}
            Err(_) => {
                bail!("{RULE_ID}: LCOV report {rel} is missing or outside the repository");
            }
        }
    }
    if match_count == 0 {
        bail!("{RULE_ID}: LCOV report glob {entry} matched no files");
    }
    if nonempty_matched == 0 {
        bail!("{RULE_ID}: LCOV report glob {entry} matched only empty files");
    }
    Ok(())
}

fn join_rel(static_parts: &[&str], suffix: &str) -> String {
    if static_parts.is_empty() {
        suffix.to_owned()
    } else if suffix.is_empty() {
        static_parts.join("/")
    } else {
        format!("{}/{suffix}", static_parts.join("/"))
    }
}

#[cfg(test)]
#[path = "lcov_files_tests.rs"]
mod tests;
