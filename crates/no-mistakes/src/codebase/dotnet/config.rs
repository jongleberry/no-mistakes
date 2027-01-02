use regex::Regex;
use std::collections::HashSet;
use std::path::Path;
use std::sync::LazyLock;

use super::{
    normalize_path, resolve_msbuild_path, DotnetConfigProject, DotnetConfiguredProjects,
    DotnetSolutionDiagnostic,
};

pub const MALFORMED_SLNX_PREFIX: &str = "malformed .slnx XML:";

pub(crate) fn config_projects(
    config: &crate::config::v2::schema::DotnetConfig,
) -> Vec<DotnetConfigProject> {
    config
        .projects
        .iter()
        .filter(|(_, project)| !project.project.trim().is_empty())
        .map(|(name, project)| DotnetConfigProject {
            name: name.clone(),
            project: project.project.clone(),
            include: project.include.clone(),
            exclude: project.exclude.clone(),
            test: project.test,
        })
        .collect()
}

pub fn configured_projects(
    root: &Path,
    config: &crate::config::v2::schema::DotnetConfig,
) -> Vec<DotnetConfigProject> {
    configured_projects_with_diagnostics(root, config).projects
}

pub(crate) fn configured_projects_with_diagnostics(
    root: &Path,
    config: &crate::config::v2::schema::DotnetConfig,
) -> DotnetConfiguredProjects {
    let root = normalize_path(root);
    let mut projects = config_projects(config);
    let mut seen = projects
        .iter()
        .map(|project| normalize_path(&crate::config::resolve(&root, Path::new(&project.project))))
        .collect::<HashSet<_>>();
    let (solution_items, solution_errors) = solution_projects(&root, config);
    for project in solution_items {
        let project_path =
            normalize_path(&crate::config::resolve(&root, Path::new(&project.project)));
        if seen.insert(project_path) {
            projects.push(project);
        }
    }
    DotnetConfiguredProjects {
        projects,
        solution_errors,
    }
}

fn solution_projects(
    root: &Path,
    config: &crate::config::v2::schema::DotnetConfig,
) -> (Vec<DotnetConfigProject>, Vec<DotnetSolutionDiagnostic>) {
    let mut projects = Vec::new();
    let mut errors = Vec::new();
    for solution in &config.solutions {
        let solution_path = resolve_msbuild_path(root, solution);
        let result = std::fs::read_to_string(&solution_path)
            .map_err(|error| format!("cannot read configured solution: {error}"))
            .and_then(|source| parse_solution_projects_for_path(root, &solution_path, &source));
        match result {
            Ok(parsed) => projects.extend(parsed),
            Err(message) => errors.push(DotnetSolutionDiagnostic {
                path: solution_path,
                message,
            }),
        }
    }
    (projects, errors)
}

#[doc(hidden)]
pub fn is_dotnet_lockfile(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    if name == "packages.lock.json" {
        return true;
    }
    name.strip_prefix("packages.")
        .and_then(|suffix| suffix.strip_suffix(".lock.json"))
        .is_some_and(|variant| !variant.is_empty())
}

#[doc(hidden)]
pub fn is_solution_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.ends_with(".sln") || lower.ends_with(".slnx")
}

#[doc(hidden)]
pub fn parse_solution_projects_for_path(
    root: &Path,
    solution_path: &Path,
    source: &str,
) -> Result<Vec<DotnetConfigProject>, String> {
    let solution_dir = solution_path.parent().unwrap_or(root);
    let is_slnx = solution_path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("slnx"));
    if is_slnx {
        parse_slnx_projects(root, solution_dir, source)
    } else {
        Ok(parse_solution_projects(root, solution_dir, source))
    }
}

fn parse_slnx_projects(
    root: &Path,
    solution_dir: &Path,
    source: &str,
) -> Result<Vec<DotnetConfigProject>, String> {
    let doc = roxmltree::Document::parse(source)
        .map_err(|error| format!("{MALFORMED_SLNX_PREFIX} {error}"))?;
    Ok(doc
        .descendants()
        .filter(|node| node.is_element() && node.tag_name().name().eq_ignore_ascii_case("Project"))
        .filter_map(|node| {
            let raw_path = node
                .attributes()
                .find(|attr| attr.name().eq_ignore_ascii_case("Path"))?
                .value();
            if !raw_path.to_ascii_lowercase().ends_with(".csproj") {
                return None;
            }
            let project_path = resolve_msbuild_path(solution_dir, raw_path);
            let name = project_path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or(raw_path)
                .to_string();
            Some(DotnetConfigProject {
                name,
                project: crate::codebase::ts_source::relative_slash_path(root, &project_path),
                include: Vec::new(),
                exclude: Vec::new(),
                test: false,
            })
        })
        .collect())
}

fn parse_solution_projects(
    root: &Path,
    solution_dir: &Path,
    source: &str,
) -> Vec<DotnetConfigProject> {
    static SOLUTION_PROJECT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?m)^Project\("\{[^"]+\}"\)\s*=\s*"([^"]+)",\s*"([^"]+\.csproj)""#)
            .expect("valid regex")
    });
    SOLUTION_PROJECT
        .captures_iter(source)
        .filter_map(|cap| {
            let name = cap.get(1)?.as_str().to_string();
            let project_path = resolve_msbuild_path(solution_dir, cap.get(2)?.as_str());
            Some(DotnetConfigProject {
                name,
                project: crate::codebase::ts_source::relative_slash_path(root, &project_path),
                include: Vec::new(),
                exclude: Vec::new(),
                test: false,
            })
        })
        .collect()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "config_tests.rs"]
mod tests;
