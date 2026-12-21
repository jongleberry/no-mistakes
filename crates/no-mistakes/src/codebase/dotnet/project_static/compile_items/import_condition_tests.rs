use super::condition_guards_missing_import;
use crate::codebase::dotnet::msbuild_paths::{
    resolve_get_path_of_file_above, resolve_msbuild_dir_expression, GetPathResolution,
};
use crate::codebase::dotnet::normalize_path;
use std::path::Path;

#[test]
fn static_fallback_preserves_msbuild_project_dir_concatenation_and_literal_getpath_names() {
    let dir = normalize_path(Path::new("/repo/src/App"));
    assert_eq!(
        resolve_msbuild_dir_expression(&dir, Some(&dir), "$(MSBuildProjectDirectory)Extra"),
        Some(normalize_path(Path::new("/repo/src/AppExtra")))
    );
    assert_eq!(
        resolve_msbuild_dir_expression(
            &dir,
            Some(&dir),
            "$(MSBuildProjectDirectory)Extra/deps.props"
        ),
        Some(normalize_path(Path::new("/repo/src/AppExtra/deps.props")))
    );
    assert_eq!(
        resolve_msbuild_dir_expression(
            &dir,
            Some(&dir),
            "$(MSBuildProjectDirectory)/Extra/deps.props"
        ),
        Some(normalize_path(Path::new("/repo/src/App/Extra/deps.props")))
    );
    assert_eq!(
        resolve_msbuild_dir_expression(&dir, Some(&dir), "$(MSBuildProjectDirectory)"),
        Some(dir.clone())
    );
    assert_eq!(
        resolve_msbuild_dir_expression(&dir, Some(&dir), "$(MSBuildProjectDirectory)$(Bad)"),
        None
    );

    let proj = dir.join("App.csproj");
    assert_eq!(
        resolve_get_path_of_file_above(&proj, "getpathoffileabove.props", Some(&dir), |_| false),
        None
    );
    assert_eq!(
        resolve_get_path_of_file_above(
            &proj,
            "$(MSBuildThisFileDirectory)getpathoffileabove.props",
            Some(&dir),
            |_| false
        ),
        None
    );
    assert_eq!(
        resolve_get_path_of_file_above(
            &proj,
            "$([MSBuild]::GetPathOfFileAbove('a.props', $(Bad)))",
            Some(&dir),
            |_| false
        ),
        Some(GetPathResolution::Unresolvable)
    );
}

#[test]
fn static_fallback_condition_guard_only_suppresses_proven_optional_missing_imports() {
    let raw = "$([MSBuild]::GetPathOfFileAbove('absent.props', '$(MSBuildThisFileDirectory)..'))";
    assert!(condition_guards_missing_import("false", raw, raw));
    assert!(condition_guards_missing_import(
        &format!("Exists({raw})"),
        raw,
        raw
    ));
    assert!(condition_guards_missing_import(
        &format!("Exists('{raw}')"),
        raw,
        raw
    ));
    assert!(condition_guards_missing_import(
        &format!("'{raw}' != ''"),
        raw,
        raw
    ));
    assert!(condition_guards_missing_import(
        &format!("'' != '{raw}'"),
        raw,
        raw
    ));
    assert!(condition_guards_missing_import(
        &format!("'$(UseParent)' == 'true' And ('{raw}' != '')"),
        raw,
        raw
    ));
    assert!(!condition_guards_missing_import(
        "'$(Configuration)' == 'Release'",
        raw,
        raw
    ));
    assert!(!condition_guards_missing_import(
        &format!("'$(Configuration)' == 'Release' Or Exists({raw})"),
        raw,
        raw
    ));
    assert!(!condition_guards_missing_import(
        &format!("!Exists({raw})"),
        raw,
        raw
    ));
    assert!(!condition_guards_missing_import(
        "Exists((unbalanced)",
        raw,
        raw
    ));
    assert!(!condition_guards_missing_import("''", raw, raw));
    assert!(!condition_guards_missing_import("é == é", raw, raw));
    assert!(!condition_guards_missing_import("é != ü", raw, raw));
    assert!(condition_guards_missing_import(
        &format!("é == é And '{raw}' != ''"),
        raw,
        raw
    ));
    assert!(!condition_guards_missing_import(
        &format!("é == é Or Exists({raw})"),
        raw,
        raw
    ));
    let wrong_case =
        "$([MSBuild]::GetPathOfFileAbove('Absent.props', '$(MSBuildThisFileDirectory)..'))";
    assert!(!condition_guards_missing_import(
        &format!("Exists({wrong_case})"),
        raw,
        raw
    ));
    assert!(!condition_guards_missing_import(
        &format!("'{wrong_case}' != ''"),
        raw,
        raw
    ));
}

#[test]
fn static_fallback_keeps_package_and_global_removals_separate() {
    use crate::codebase::dotnet::project_static::parse_project_static;
    use std::collections::BTreeSet;
    let root = normalize_path(Path::new("/repo/app"));
    let facts = parse_project_static(
        &root.join("App.csproj"),
        r#"<Project>
            <ItemGroup>
              <PackageReference Include="Shared.Pkg" />
              <GlobalPackageReference Remove="Shared.Pkg" />
              <GlobalPackageReference Include="Global.Pkg" />
              <PackageReference Remove="Global.Pkg" />
              <GlobalPackageReference Include="$(UnresolvedGlobal)" />
            </ItemGroup>
          </Project>"#,
        &[],
    );
    assert_eq!(
        facts.package_references,
        BTreeSet::from(["Global.Pkg".to_string(), "Shared.Pkg".to_string()])
    );
    assert_eq!(
        facts.unresolved_package_references,
        BTreeSet::from(["$(UnresolvedGlobal)".to_string()])
    );

    let disabled = parse_project_static(
        &root.join("App.csproj"),
        r#"<Project>
            <PropertyGroup><ManagePackageVersionsCentrally>false</ManagePackageVersionsCentrally></PropertyGroup>
            <ItemGroup>
              <GlobalPackageReference Include="$(DisabledGlobal)" />
            </ItemGroup>
          </Project>"#,
        &[],
    );
    assert!(disabled.unresolved_package_references.is_empty());
}

#[test]
fn static_fallback_counts_dependency_mutations_before_upgrading_repeated_imports() {
    use crate::codebase::dotnet::project_static::parse_project_static;
    use std::path::PathBuf;
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/dotnet-static-dependencies/fixture"),
    );
    let project = root.join("apps/team/RepeatedApp/RepeatedApp.csproj");
    let source = std::fs::read_to_string(&project).unwrap();
    let files: Vec<_> = crate::codebase::ts_source::discover_visible_paths(&root)
        .into_iter()
        .map(|path| normalize_path(&path))
        .collect();
    let facts = parse_project_static(&project, &source, &files);
    assert!(facts.package_references.contains("Kept.Pkg"));
}
