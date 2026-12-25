impl DepGraph {
    pub(crate) fn dotnet_project_diagnostics(
        &self,
    ) -> &[crate::codebase::dotnet::DotnetSolutionDiagnostic] {
        &self.dotnet_project_diagnostics
    }
}

fn dotnet_project_diagnostics(
    facts: &crate::codebase::dotnet::DotnetFactMap,
) -> Vec<crate::codebase::dotnet::DotnetSolutionDiagnostic> {
    let mut diagnostics = Vec::new();
    let mut seen_imports = std::collections::BTreeSet::new();
    for project in facts.projects.values() {
        let path = &project.project_path;
        if let Some(error) = &project.xml_error {
            diagnostics.push(crate::codebase::dotnet::DotnetSolutionDiagnostic {
                path: path.clone(),
                message: format!("malformed MSBuild XML: {error}"),
            });
        }
        for (import_path, error) in &project.import_xml_errors {
            if seen_imports.insert(import_path.clone()) {
                diagnostics.push(crate::codebase::dotnet::DotnetSolutionDiagnostic {
                    path: import_path.clone(),
                    message: format!("malformed MSBuild XML: {error}"),
                });
            }
        }
        for skipped in &project.skipped_imports {
            diagnostics.push(crate::codebase::dotnet::DotnetSolutionDiagnostic {
                path: path.clone(),
                message: skipped.clone(),
            });
        }
        push_unresolved(
            &mut diagnostics,
            path,
            "PackageReference",
            &project.unresolved_package_references,
        );
        push_unresolved(
            &mut diagnostics,
            path,
            "ProjectReference",
            &project.unresolved_project_references,
        );
    }
    diagnostics
}

fn push_unresolved(
    diagnostics: &mut Vec<crate::codebase::dotnet::DotnetSolutionDiagnostic>,
    path: &Path,
    item_kind: &str,
    items: &std::collections::BTreeSet<String>,
) {
    if items.is_empty() {
        return;
    }
    let joined = items
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join("`, `");
    diagnostics.push(crate::codebase::dotnet::DotnetSolutionDiagnostic {
        path: path.to_path_buf(),
        message: format!("Static MSBuild analysis could not resolve {item_kind} Include `{joined}`"),
    });
}
