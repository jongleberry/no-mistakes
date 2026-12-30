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

#[test]
fn discovered_msbuild_fallback_lists_preview_five_projects_and_explain_all() {
    use crate::codebase::ts_source::{FileInventory, SourceStore};
    use crate::tests::{TestFramework, WarningFiles};
    let root = Path::new("/repo");
    let sources = SourceStore::new(std::sync::Arc::new(FileInventory::from_paths(&[])));
    let mut facts = DotnetFactMap::default();
    for i in (1..=6).rev() {
        let project_path = root.join(format!("App{i}.csproj"));
        sources.record_msbuild_error(
            &project_path,
            "dotnet executable unavailable: missing".into(),
        );
        sources.record_msbuild_import_error(
            &root.join("shared.props"),
            &project_path,
            "invalid".into(),
        );
        facts.discovered_copy_owners.push(DotnetProjectFacts {
            project_path,
            ..Default::default()
        });
    }
    let first = "App1.csproj, App2.csproj, App3.csproj, App4.csproj, App5.csproj";
    let preview = format!("{first} and 1 more (see all 6 with `no-mistakes tests plan dotnet --format explain` using the same inputs)");
    for (files, expected) in [
        (WarningFiles::Framework(TestFramework::Dotnet), preview),
        (WarningFiles::All, format!("{first}, App6.csproj")),
    ] {
        let warnings = super::evaluation(root, &sources, &facts, files);
        assert_eq!(warnings.len(), 2);
        assert!(
            warnings
                .iter()
                .all(|w| w.r#type == "dotnet-msbuild-fallback" && w.message.contains(&expected)),
            "{warnings:?}"
        );
        assert!(warnings.iter().any(|w| w.file == "shared.props"));
    }
}
