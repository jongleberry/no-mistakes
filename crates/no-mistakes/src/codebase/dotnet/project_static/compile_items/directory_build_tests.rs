use super::*;
use crate::codebase::dotnet::project_static::parse_project_static;
use std::collections::BTreeMap;

fn norm(path: &str) -> PathBuf {
    crate::codebase::dotnet::normalize_path(Path::new(path))
}

#[test]
fn record_override_expands_builtins_and_known_properties() {
    let base = norm("/repo/apps/Sub");
    let project_dir = norm("/repo/apps/App");
    let mut properties = BTreeMap::from([("sharedroot".to_string(), "shared".to_string())]);
    let mut slot = DirectoryBuildPath::Auto;

    record_override(
        &mut slot,
        "$(MSBuildThisFileDirectory)../../$(SharedRoot)/Custom.targets",
        &base,
        &project_dir,
        &properties,
        false,
    );
    assert_eq!(
        slot,
        DirectoryBuildPath::Explicit(norm("/repo/shared/Custom.targets"))
    );

    record_override(
        &mut slot,
        "$(MSBuildProjectDirectory)/Local.props",
        &base,
        &project_dir,
        &properties,
        false,
    );
    assert_eq!(
        slot,
        DirectoryBuildPath::Explicit(norm("/repo/apps/App/Local.props"))
    );

    record_override(&mut slot, "   ", &base, &project_dir, &properties, false);
    assert_eq!(slot, DirectoryBuildPath::Auto);

    properties.insert("loop".to_string(), "$(Loop)".to_string());
    record_override(
        &mut slot,
        "$(Loop)",
        &base,
        &project_dir,
        &properties,
        false,
    );
    assert_eq!(slot, DirectoryBuildPath::Unresolved("$(Loop)".to_string()));
}

#[test]
fn record_override_marks_conditional_and_unknown_values_unresolved() {
    let base = norm("/repo/apps/App");
    let properties = BTreeMap::new();
    let mut slot = DirectoryBuildPath::Auto;

    record_override(
        &mut slot,
        "../../shared/Custom.targets",
        &base,
        &base,
        &properties,
        true,
    );
    assert_eq!(
        slot,
        DirectoryBuildPath::Unresolved("../../shared/Custom.targets".to_string())
    );

    record_override(
        &mut slot,
        "$(UnknownDir)/Custom.targets",
        &base,
        &base,
        &properties,
        false,
    );
    assert_eq!(
        slot,
        DirectoryBuildPath::Unresolved("$(UnknownDir)/Custom.targets".to_string())
    );

    record_override(&mut slot, "", &base, &base, &properties, true);
    assert_eq!(
        slot,
        DirectoryBuildPath::Unresolved("$(UnknownDir)/Custom.targets".to_string())
    );

    record_override(&mut slot, "$(Open", &base, &base, &properties, false);
    assert_eq!(slot, DirectoryBuildPath::Unresolved("$(Open".to_string()));

    let mut same = DirectoryBuildPath::Explicit(norm("/repo/shared/Custom.targets"));
    record_override(
        &mut same,
        "../../shared/Custom.targets",
        &base,
        &base,
        &properties,
        true,
    );
    assert_eq!(
        same,
        DirectoryBuildPath::Explicit(norm("/repo/shared/Custom.targets"))
    );
}

#[test]
fn record_override_handles_filesystem_root_project_dir_and_empty_expansion() {
    let root = norm("/");
    let properties = BTreeMap::from([("emptyvar".to_string(), "".to_string())]);
    let mut slot = DirectoryBuildPath::Explicit(norm("/old.props"));
    record_override(&mut slot, "$(EmptyVar)", &root, &root, &properties, false);
    assert_eq!(slot, DirectoryBuildPath::Auto);

    record_override(
        &mut slot,
        "$(MSBuildProjectDirectory)Custom.props",
        &root,
        &root,
        &properties,
        false,
    );
    assert_eq!(slot, DirectoryBuildPath::Explicit(norm("/Custom.props")));
}

#[test]
fn static_parser_respects_props_ordering_missing_and_unresolved_overrides() {
    let root = norm("/repo");
    let custom_props = root.join("shared/Custom.props");
    let missing_targets = root.join("shared/DoesNotExist.targets");

    let explicit = parse_project_static(
        &root.join("apps/Custom/Custom.csproj"),
        r#"<Project>
          <PropertyGroup>
            <DirectoryBuildPropsPath>$(MSBuildThisFileDirectory)../../shared/Custom.props</DirectoryBuildPropsPath>
          </PropertyGroup>
          <Import Project="Sdk.props" Sdk="Microsoft.NET.Sdk" />
          <Import Project="Sdk.targets" Sdk="Microsoft.NET.Sdk" />
        </Project>"#,
        std::slice::from_ref(&custom_props),
    );
    assert_eq!(
        explicit.directory_build_props_path,
        DirectoryBuildPath::Explicit(custom_props)
    );

    let late = parse_project_static(
        &root.join("apps/Late/Late.csproj"),
        r#"<Project Sdk="Microsoft.NET.Sdk">
          <PropertyGroup>
            <DirectoryBuildPropsPath>../../shared/Custom.props</DirectoryBuildPropsPath>
          </PropertyGroup>
        </Project>"#,
        &[],
    );
    assert_eq!(late.directory_build_props_path, DirectoryBuildPath::Auto);

    let missing = parse_project_static(
        &root.join("apps/Missing/Missing.csproj"),
        r#"<Project Sdk="Microsoft.NET.Sdk">
          <PropertyGroup>
            <DirectoryBuildTargetsPath>../../shared/DoesNotExist.targets</DirectoryBuildTargetsPath>
          </PropertyGroup>
        </Project>"#,
        &[],
    );
    assert_eq!(
        missing.directory_build_targets_path,
        DirectoryBuildPath::Explicit(missing_targets)
    );
    assert!(missing
        .skipped_imports
        .iter()
        .any(|m| m.contains("DoesNotExist.targets")));

    let dynamic = parse_project_static(
        &root.join("apps/Dynamic/Dynamic.csproj"),
        r#"<Project Sdk="Microsoft.NET.Sdk">
          <PropertyGroup>
            <DirectoryBuildTargetsPath>$(UnknownDir)/Dynamic.targets</DirectoryBuildTargetsPath>
          </PropertyGroup>
        </Project>"#,
        &[],
    );
    assert_eq!(
        dynamic.directory_build_targets_path,
        DirectoryBuildPath::Unresolved("$(UnknownDir)/Dynamic.targets".to_string())
    );
    assert!(dynamic
        .skipped_imports
        .iter()
        .any(|m| m.contains("DirectoryBuildTargetsPath")));

    let dynamic_props = parse_project_static(
        &root.join("apps/DynamicProps/DynamicProps.csproj"),
        r#"<Project>
          <PropertyGroup>
            <DirectoryBuildPropsPath>$(UnknownDir)/Dynamic.props</DirectoryBuildPropsPath>
          </PropertyGroup>
          <Import Project="Sdk.props" Sdk="Microsoft.NET.Sdk" />
        </Project>"#,
        &[],
    );
    assert!(dynamic_props
        .skipped_imports
        .iter()
        .any(|m| m.contains("DirectoryBuildPropsPath")));
}

#[test]
fn static_fallback_warnings_report_missing_and_dynamic_directory_build_overrides() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/codebase-analysis/dotnet-directory-build-overrides/fixture"),
    );
    let all_files = crate::codebase::ts_source::discover_files(&root, &[]);
    let mut static_facts = crate::codebase::dotnet::DotnetFactMap::default();
    for rel in [
        "apps/MissingOverride/MissingOverride.csproj",
        "apps/DynamicOverride/DynamicOverride.csproj",
    ] {
        let project_path = root.join(rel);
        let source = std::fs::read_to_string(&project_path).expect("saved fixture csproj");
        let parsed = parse_project_static(&project_path, &source, &all_files);
        static_facts.projects.insert(project_path, parsed);
    }
    let mut warnings = Vec::new();
    crate::tests::plan::dotnet_warnings::extend(&mut warnings, &root, &static_facts);
    assert!(warnings.iter().any(|w| {
        w.file == "apps/MissingOverride/MissingOverride.csproj"
            && w.message.contains("DoesNotExist.targets")
    }));
    assert!(warnings.iter().any(|w| {
        w.file == "apps/DynamicOverride/DynamicOverride.csproj"
            && w.message.contains("DirectoryBuildTargetsPath")
    }));
}
