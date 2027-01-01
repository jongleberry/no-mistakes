use crate::codebase::dotnet::{
    collect_dotnet_facts_with_sources, configured_projects, DotnetFactMap,
};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{discover_files_from_visible, VisiblePathSnapshot};
use crate::config::resolve;
use std::path::{Path, PathBuf};

/// Whether a .NET project that failed to load could own `test`, and so change
/// an answer about it: a C# test, or one under a failed project's folder or in
/// its compile items. `failed` holds the root-relative files a plan reported:
/// projects, or MSBuild files that projects import.
pub fn dotnet_failure_could_own(
    root: &Path,
    config_path: Option<&Path>,
    test: &str,
    failed: &[&str],
) -> anyhow::Result<bool> {
    could_own_with_facts(root, config_path, test, failed, None)
}

/// [`dotnet_failure_could_own`] over the facts of a live plan. Without them, as
/// for a saved plan, they are collected here.
#[doc(hidden)]
pub fn could_own_with_facts(
    root: &Path,
    config_path: Option<&Path>,
    test: &str,
    failed: &[&str],
    planned: Option<&DotnetFactMap>,
) -> anyhow::Result<bool> {
    let is_csharp = Path::new(test)
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("cs"));
    if failed.is_empty() || is_csharp {
        return Ok(!failed.is_empty());
    }
    let config = crate::config::v2::load_v2_config(root, config_path)?;
    let configured = configured_projects(root, &config.tests.dotnet);
    let collected;
    let facts = match planned {
        Some(facts) => facts,
        None => {
            let snapshot = VisiblePathSnapshot::new(root);
            let files = discover_files_from_visible(
                root,
                &config.filesystem.skip_directories,
                &snapshot.paths_for(root),
            );
            let sources = snapshot.source_store_for(root);
            collected =
                collect_dotnet_facts_with_sources(root, &files, &configured, Some(&sources));
            &collected
        }
    };
    let absolute = |file: &str| normalize_path(&resolve(root, Path::new(file)));
    let test = absolute(test);
    let known: Vec<PathBuf> = configured
        .iter()
        .map(|project| absolute(&project.project))
        .collect();
    let owns = |project: &PathBuf| {
        project.parent().is_some_and(|dir| test.starts_with(dir))
            || facts
                .files_by_project
                .get(project)
                .is_some_and(|items| items.contains(&test))
    };
    Ok(failed.iter().map(|file| absolute(file)).any(|file| {
        if known.contains(&file) {
            return owns(&file);
        }
        let mut importers = facts
            .projects
            .values()
            .filter(|project| project.import_xml_errors.contains_key(&file))
            .peekable();
        // A saved plan can name an import that has since been fixed.
        if importers.peek().is_none() {
            return known.iter().any(owns);
        }
        importers.any(|project| owns(&project.project_path))
    }))
}
