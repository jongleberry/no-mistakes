use super::Warning;
use crate::codebase::dotnet::DotnetFactMap;
use crate::codebase::ts_source::relative_slash_path;
use std::path::Path;

pub(in crate::tests) fn evaluation(
    root: &Path,
    sources: &crate::codebase::ts_source::SourceStore,
    facts: &DotnetFactMap,
    files: crate::tests::WarningFiles,
) -> Vec<Warning> {
    let discovered: std::collections::HashSet<_> = facts
        .discovered_copy_owners
        .iter()
        .map(|owner| &owner.project_path)
        .collect();
    crate::codebase::dotnet::project_failures_with_files(
        root,
        sources.msbuild_errors(),
        &[],
        |path| {
            facts.projects.contains_key(path)
                || facts.failed_projects.contains(path)
                || discovered.contains(path)
        },
        "dotnet",
        |names| files.render(names.into_iter(), ", "),
    )
    .into_iter()
    .map(|failure| Warning {
        r#type: "dotnet-msbuild-fallback".into(),
        file: failure
            .file
            .as_deref()
            .map_or_else(|| ".".into(), crate::invocation::RepoPath::slash_os_display),
        line: None,
        message: failure.message,
    })
    .collect()
}

#[cfg(test)]
pub(crate) fn extend(warnings: &mut Vec<Warning>, root: &Path, facts: &DotnetFactMap) {
    extend_with_files(warnings, root, facts, Default::default());
}

pub(in crate::tests) fn extend_with_files(
    warnings: &mut Vec<Warning>,
    root: &Path,
    facts: &DotnetFactMap,
    files: crate::tests::WarningFiles,
) {
    for project in facts.copy_projects() {
        let mut details = Vec::new();
        if let Some(error) = &project.xml_error {
            details.push(format!("Fix the malformed MSBuild XML: {error}"));
        }
        let mut imports = Vec::new();
        for (import_path, error) in &project.import_xml_errors {
            let rel = relative_slash_path(root, import_path);
            imports.push(format!("Fix the malformed MSBuild XML in `{rel}`: {error}"));
        }
        if !imports.is_empty() {
            imports.sort_unstable();
            details.push(files.render(imports.into_iter(), "; "));
        }
        if !project.skipped_imports.is_empty() {
            details.push(files.render(project.skipped_imports.iter().cloned(), "; "));
        }
        if !project.unresolved_compile_includes.is_empty() {
            let includes = files.quoted(project.unresolved_compile_includes.iter());
            details.push(format!(
                "Static MSBuild analysis could not resolve Compile Include {includes}; possible compile items were retained"
            ));
        }
        if !project.unresolved_package_references.is_empty() {
            let items = project
                .unresolved_package_references
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join("`, `");
            details.push(format!(
                "Static MSBuild analysis could not resolve PackageReference Include `{items}`"
            ));
        }
        if !project.unresolved_project_references.is_empty() {
            let items = files.quoted(project.unresolved_project_references.iter());
            details.push(format!(
                "Static MSBuild analysis could not resolve ProjectReference Include {items}"
            ));
        }
        if details.is_empty() {
            continue;
        }
        warnings.push(Warning {
            r#type: "dotnet-incomplete-project".into(),
            file: relative_slash_path(root, &project.project_path),
            line: None,
            message: format!("Incomplete project analysis. {}", details.join("; ")),
        });
    }
}

pub(super) fn copied_inputs(
    warnings: &mut Vec<Warning>,
    root: &Path,
    facts: &DotnetFactMap,
    changed: &[std::path::PathBuf],
) {
    let copied: std::collections::HashSet<_> = facts
        .copy_projects()
        .flat_map(|project| &project.copied_files)
        .collect();
    for path in changed.iter().filter(|path| copied.contains(path)) {
        let file = relative_slash_path(root, path);
        warnings.push(Warning {
            r#type: "unaccounted-change".into(),
            message: format!("MSBuild copies `{file}` to output. Individual test readers are unknown. Run the affected project’s suite."),
            file,
            line: None,
        });
    }
}

#[cfg(test)]
#[path = "dotnet_warnings_tests.rs"]
mod dotnet_warnings_tests;
