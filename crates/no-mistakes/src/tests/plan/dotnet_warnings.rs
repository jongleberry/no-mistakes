use super::{TestPlan, Warning};
use crate::codebase::dotnet::DotnetFactMap;
use crate::codebase::ts_source::relative_slash_path;
use std::path::Path;

pub(super) fn extend(plan: &mut TestPlan, root: &Path, facts: &DotnetFactMap) {
    for project in facts.projects.values() {
        let mut details = Vec::new();
        if let Some(error) = &project.xml_error {
            details.push(format!("Fix the malformed MSBuild XML: {error}"));
        }
        if !project.unresolved_compile_includes.is_empty() {
            let includes = project
                .unresolved_compile_includes
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join("`, `");
            details.push(format!(
                "Static MSBuild analysis could not resolve Compile Include `{includes}`; possible compile items were retained"
            ));
        }
        if details.is_empty() {
            continue;
        }
        plan.warnings.push(Warning {
            r#type: "dotnet-incomplete-project".into(),
            file: relative_slash_path(root, &project.project_path),
            line: None,
            message: format!("Incomplete project analysis. {}", details.join("; ")),
        });
    }
}
