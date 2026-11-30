use super::{root_entries, LANGUAGES};
use crate::codebase::rules::path_filter::RulePathFilter;
use crate::config::v2::NoMistakesConfig;
use std::path::{Path, PathBuf};

pub(super) type Files = Vec<(PathBuf, &'static str)>;

/// Files under each configured language root, before the rule's path filter.
pub(super) fn rooted_files(
    root: &Path,
    config: &NoMistakesConfig,
    languages: &[String],
    visible: &[PathBuf],
) -> Files {
    let mut files = Vec::new();
    for language in languages {
        let Some((_, extensions)) = LANGUAGES.iter().find(|(id, _)| *id == language) else {
            continue;
        };
        let roots = scan_roots(root, &root_entries(config, language), language);
        for path in visible {
            let Some(found) = path.extension().and_then(|ext| ext.to_str()) else {
                continue;
            };
            let Some(extension) = extensions
                .iter()
                .copied()
                .find(|candidate| *candidate == found)
            else {
                continue;
            };
            if roots.iter().any(|dir| path.starts_with(dir)) {
                files.push((path.clone(), extension));
            }
        }
    }
    files.sort();
    files.dedup();
    files
}

pub(super) fn filtered(rooted: &Files, filter: &RulePathFilter) -> Files {
    rooted
        .iter()
        .filter(|(path, _)| filter.is_match(path))
        .cloned()
        .collect()
}

#[cfg(test)]
pub(super) fn selected_files(
    root: &Path,
    config: &NoMistakesConfig,
    languages: &[String],
    visible: &[PathBuf],
    filter: &RulePathFilter,
) -> Files {
    filtered(&rooted_files(root, config, languages, visible), filter)
}

fn scan_roots(root: &Path, entries: &[String], language: &str) -> Vec<PathBuf> {
    if language != "dotnet" {
        return crate::codebase::lang_frontends::configured_roots(root, entries);
    }
    entries
        .iter()
        .map(|entry| {
            let mut path = crate::codebase::ts_resolver::normalize_path(
                &root.join(entry.trim_end_matches('/')),
            );
            if matches!(
                path.extension().and_then(|ext| ext.to_str()),
                Some("csproj" | "fsproj" | "vbproj")
            ) {
                path.pop();
            }
            path
        })
        .collect()
}
