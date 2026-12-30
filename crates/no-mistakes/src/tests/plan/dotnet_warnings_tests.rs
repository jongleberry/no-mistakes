use super::extend;
use crate::codebase::dotnet::{DotnetFactMap, DotnetProjectFacts};
use std::collections::BTreeSet;
use std::path::Path;

#[test]
fn skipped_import_warning_names_the_import_and_reason() {
    let mut facts = DotnetFactMap::default();
    let project = Path::new("/repo/app/App.csproj").to_path_buf();
    facts.projects.insert(
        project.clone(),
        DotnetProjectFacts {
            project_path: project,
            skipped_imports: BTreeSet::from([
                "Skipped MSBuild import `missing.props` because it is missing from the file inventory"
                    .to_string(),
            ]),
            ..Default::default()
        },
    );
    let mut warnings = Vec::new();
    extend(&mut warnings, Path::new("/repo"), &facts);
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].r#type, "dotnet-incomplete-project");
    assert_eq!(warnings[0].file, "app/App.csproj");
    assert!(warnings[0].message.contains("missing.props"));
    assert!(warnings[0].message.contains("file inventory"));
}

#[test]
fn unresolved_package_and_project_references_emit_warnings() {
    let mut facts = DotnetFactMap::default();
    let project = Path::new("/repo/app/App.csproj").to_path_buf();
    facts.projects.insert(
        project.clone(),
        DotnetProjectFacts {
            project_path: project,
            unresolved_package_references: BTreeSet::from(["$(DynamicPkg)".to_string()]),
            unresolved_project_references: BTreeSet::from(["$(SharedProj)".to_string()]),
            ..Default::default()
        },
    );
    let mut warnings = Vec::new();
    extend(&mut warnings, Path::new("/repo"), &facts);
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].r#type, "dotnet-incomplete-project");
    assert!(warnings[0]
        .message
        .contains("PackageReference Include `$(DynamicPkg)`"));
    assert!(warnings[0]
        .message
        .contains("ProjectReference Include `$(SharedProj)`"));
}

#[test]
fn msbuild_file_preview_keeps_five_and_explains_all_six() {
    let mut facts = DotnetFactMap::default();
    let project = Path::new("/repo/app/App.csproj").to_path_buf();
    facts.projects.insert(
        project.clone(),
        DotnetProjectFacts {
            project_path: project,
            unresolved_compile_includes: (1..=6)
                .rev()
                .map(|i| format!("$(Sources)/Part{i}.cs"))
                .collect(),
            ..Default::default()
        },
    );
    let mut warnings = Vec::new();
    extend(&mut warnings, Path::new("/repo"), &facts);
    let preview = &warnings[0].message;
    assert!(preview.contains("`$(Sources)/Part5.cs` and 1 more"));
    assert!(!preview.contains("Part6.cs"));
    super::extend_with_files(
        &mut warnings,
        Path::new("/repo"),
        &facts,
        crate::tests::WarningFiles::All,
    );
    assert!(warnings[1].message.contains("`$(Sources)/Part6.cs`"));
    assert_eq!(warnings[0].r#type, warnings[1].r#type);
}
