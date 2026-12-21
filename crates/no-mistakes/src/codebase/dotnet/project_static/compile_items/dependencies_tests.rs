use crate::codebase::dotnet::normalize_path;
use crate::codebase::dotnet::project_static::parse_project_static;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn saved_deps_fixture() -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/dotnet-static-dependencies/fixture"),
    )
}

fn parse_saved(root: &Path, project: &Path) -> crate::codebase::dotnet::DotnetProjectFacts {
    let source = std::fs::read_to_string(project).unwrap();
    let files: Vec<_> = crate::codebase::ts_source::discover_visible_paths(root)
        .into_iter()
        .map(|path| normalize_path(&path))
        .collect();
    parse_project_static(project, &source, &files)
}

#[test]
fn static_fallback_collects_inherited_packages_projects_and_reports_unresolved() {
    let root = saved_deps_fixture();
    let facts = parse_saved(&root, &root.join("apps/team/WebApp/WebApp.csproj"));
    assert_eq!(
        facts.package_references,
        BTreeSet::from([
            "From.CentralGlobal".to_string(),
            "From.Property".to_string(),
            "From.SharedProps".to_string(),
        ])
    );
    assert_eq!(
        facts.project_references,
        BTreeSet::from([root.join("shared/Core/Core.csproj")])
    );
    assert_eq!(
        facts.unresolved_package_references,
        BTreeSet::from(["$(UnknownPkg)".to_string()])
    );
    assert_eq!(
        facts.unresolved_project_references,
        BTreeSet::from(["$(UnknownProj)".to_string()])
    );
    assert!(facts.skipped_imports.is_empty());
}

#[test]
fn static_fallback_honors_directory_packages_opt_out_and_conditional_remove() {
    let root = saved_deps_fixture();
    let facts = parse_saved(&root, &root.join("apps/team/OptOutApp/OptOutApp.csproj"));
    assert_eq!(
        facts.package_references,
        BTreeSet::from([
            "From.BuildProps".to_string(),
            "From.SharedProps".to_string(),
        ])
    );
    assert!(!facts.package_references.contains("From.CentralGlobal"));
    assert!(!facts.package_references.contains("VersionOnly.Ignored"));
    assert!(facts.unresolved_package_references.is_empty());
    assert!(facts.unresolved_project_references.is_empty());
}

#[test]
fn static_fallback_honors_manage_package_versions_centrally_false() {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/forbidden-dependencies/fixture/dotnet-nuget-packages-props-disabled"),
    );
    let facts = parse_saved(&root, &root.join("src/App/App.csproj"));
    assert!(facts.package_references.is_empty());
}

#[test]
fn static_fallback_reports_missing_and_unresolvable_get_path_above_imports() {
    let root = normalize_path(Path::new("/repo/app"));
    let missing = parse_project_static(
        &root.join("App.csproj"),
        r#"<Project><Import Project="$([MSBuild]::GetPathOfFileAbove('absent.props', '$(MSBuildThisFileDirectory)..'))" /></Project>"#,
        &[],
    );
    assert!(missing
        .skipped_imports
        .iter()
        .any(|msg| msg.contains("absent.props") && msg.contains("no matching ancestor")));

    let bad = parse_project_static(
        &root.join("App.csproj"),
        r#"<Project><Import Project="$([MSBuild]::GetPathOfFileAbove('x.props', '$(UnknownDir)'))" /></Project>"#,
        &[],
    );
    assert!(bad
        .skipped_imports
        .iter()
        .any(|msg| msg.contains("GetPathOfFileAbove") && msg.contains("could not be resolved")));

    let optional_missing = parse_project_static(
        &root.join("App.csproj"),
        r#"<Project><Import Project="$([MSBuild]::GetPathOfFileAbove('absent.props', '$(MSBuildThisFileDirectory)..'))" Condition="false" /></Project>"#,
        &[],
    );
    assert!(optional_missing.skipped_imports.is_empty());
}

#[test]
fn static_fallback_unconditional_project_reference_remove_drops_literal_entry() {
    let root = normalize_path(Path::new("/repo/app"));
    let facts = parse_project_static(
        &root.join("App.csproj"),
        r#"<Project>
            <ItemGroup>
              <ProjectReference Include="../Lib/Lib.csproj;../Other/Other.csproj" />
              <ProjectReference Remove="../Lib/Lib.csproj" />
              <ProjectReference Remove="$(DynamicRemove)" />
            </ItemGroup>
          </Project>"#,
        &[],
    );
    assert_eq!(
        facts.project_references,
        BTreeSet::from([normalize_path(Path::new("/repo/Other/Other.csproj"))])
    );
}

#[test]
fn static_fallback_handles_wildcards_sdk_imports_and_unresolvable_paths() {
    let root = normalize_path(Path::new("/repo/app"));
    let opt_out = parse_project_static(
        &root.join("App.csproj"),
        r#"<Project>
            <PropertyGroup><ManagePackageVersionsCentrally>false</ManagePackageVersionsCentrally></PropertyGroup>
            <ItemGroup>
              <GlobalPackageReference Include="Ignored.Global" />
              <PackageReference Include="Kept.Pkg" />
              <PackageReference Remove="Kept.*" />
              <ProjectReference Include="$(MSBuildProjectDirectory)/Core/Core.csproj" />
              <ProjectReference Remove="../Lib/*.csproj" />
            </ItemGroup>
          </Project>"#,
        &[],
    );
    assert!(!opt_out.package_references.contains("Ignored.Global"));
    assert!(opt_out.package_references.contains("Kept.Pkg"));
    assert!(opt_out
        .project_references
        .contains(&normalize_path(Path::new("/repo/app/Core/Core.csproj"))));

    let facts = parse_project_static(
        &root.join("App.csproj"),
        r#"<Project>
            <Import Project="Other.props" Sdk="Custom.Sdk" />
            <Import Project="$(UnknownDir)/deps.props" />
            <Import />
          </Project>"#,
        &[],
    );
    assert!(facts.skipped_imports.iter().any(|msg| {
        msg.contains("Other.props")
            && msg.contains("Custom.Sdk")
            && msg.contains("cannot be inspected statically")
    }));
    assert!(facts
        .skipped_imports
        .iter()
        .any(|msg| msg.contains("$(UnknownDir)/deps.props") && msg.contains("MSBuild path")));
    assert_eq!(
        super::split_nonempty("A; B ; ").collect::<Vec<_>>(),
        vec!["A", "B"]
    );
    assert_eq!(
        super::resolve_ref_path(&root, &root, "$(MSBuildProjectDirectory)/Core/Core.csproj"),
        Some(root.join("Core/Core.csproj"))
    );
}

#[path = "dependencies_tests_replay.rs"]
mod replay;
