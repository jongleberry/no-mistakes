use super::{root_entries, LANGUAGES};
use anyhow::Result;
use no_mistakes_core::codebase::rules::path_filter::{retain_scoped, RulePathFilter};
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::config::v2::NoMistakesConfig;
use std::path::{Path, PathBuf};

pub(crate) type Files = Vec<(PathBuf, &'static str)>;

pub(crate) struct Selection {
    // Keep evidence of populated roots before project or rule filters.
    pub(crate) rooted: Files,
    pub(crate) selected: Files,
}

pub(crate) fn rooted_files(
    root: &Path,
    config: &NoMistakesConfig,
    languages: &[String],
    visible: &[PathBuf],
) -> Result<Selection> {
    let mut rooted = Vec::new();
    let mut files = Vec::new();
    for language in languages {
        let Some((_, extensions)) = LANGUAGES.iter().find(|(id, _)| *id == language) else {
            continue;
        };
        if language == "dotnet" {
            for project in config
                .tests
                .dotnet
                .projects
                .values()
                .filter(|p| !p.project.trim().is_empty())
            {
                let dir = project_dir(root, &project.project);
                let mut paths: Vec<_> = visible
                    .iter()
                    .filter(|path| {
                        path.starts_with(&dir) && path.extension().is_some_and(|ext| ext == "cs")
                    })
                    .cloned()
                    .collect();
                rooted.extend(paths.first().cloned().map(|path| (path, "cs")));
                retain_scoped(
                    root,
                    &project.project,
                    &project.include,
                    &project.exclude,
                    &mut paths,
                )?;
                files.extend(paths.into_iter().map(|path| (path, "cs")));
            }
            continue;
        }
        let roots = no_mistakes_core::codebase::lang_frontends::configured_roots(
            root,
            &root_entries(config, language),
        );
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
    for (path, extension) in &files {
        if !rooted.iter().any(|(_, seen)| seen == extension) {
            rooted.push((path.clone(), *extension));
        }
    }
    Ok(Selection {
        rooted,
        selected: files,
    })
}

pub(crate) fn filtered(rooted: &Files, filter: &RulePathFilter) -> Files {
    rooted
        .iter()
        .filter(|(path, _)| filter.is_match(path))
        .cloned()
        .collect()
}

fn project_dir(root: &Path, entry: &str) -> PathBuf {
    let mut path = normalize_path(&no_mistakes_core::config::resolve(
        root,
        Path::new(entry.trim_end_matches('/')),
    ));
    if matches!(
        path.extension().and_then(|ext| ext.to_str()),
        Some("csproj" | "fsproj" | "vbproj")
    ) {
        path.pop();
    }
    path
}
