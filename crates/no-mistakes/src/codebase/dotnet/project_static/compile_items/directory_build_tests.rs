use super::*;
use crate::codebase::dotnet::project_static::parse_project_static;
use std::collections::BTreeMap;
use DirectoryBuildPath as P;

fn norm(path: &str) -> PathBuf {
    crate::codebase::dotnet::normalize_path(Path::new(path))
}

#[test]
fn record_override_expands_builtins_and_known_properties() {
    let (base, dir) = (norm("/repo/apps/Sub"), norm("/repo/apps/App"));
    let mut props = BTreeMap::from([("sharedroot".into(), "shared".into())]);
    let mut slot = P::Auto;
    for (raw, expected) in [
        (
            "$(MSBuildThisFileDirectory)../../$(SharedRoot)/Custom.targets",
            P::Explicit(norm("/repo/shared/Custom.targets")),
        ),
        (
            "$(MSBuildProjectDirectory)/Local.props",
            P::Explicit(norm("/repo/apps/App/Local.props")),
        ),
        ("   ", P::Auto),
    ] {
        record_override(&mut slot, raw, &base, &dir, &props, false);
        assert_eq!(slot, expected);
    }
    props.insert("loop".into(), "$(Loop)".into());
    record_override(&mut slot, "$(Loop)", &base, &dir, &props, false);
    assert_eq!(slot, P::Unresolved("$(Loop)".into()));
}

#[test]
fn record_override_marks_conditional_and_unknown_values_unresolved() {
    let base = norm("/repo/apps/App");
    let props = BTreeMap::new();
    let mut slot = P::Auto;
    for (raw, uncertain, expected) in [
        (
            "../../shared/Custom.targets",
            true,
            P::Unresolved("../../shared/Custom.targets".into()),
        ),
        (
            "$(UnknownDir)/Custom.targets",
            false,
            P::Unresolved("$(UnknownDir)/Custom.targets".into()),
        ),
        (
            "",
            true,
            P::Unresolved("$(UnknownDir)/Custom.targets".into()),
        ),
        ("$(Open", false, P::Unresolved("$(Open".into())),
    ] {
        record_override(&mut slot, raw, &base, &base, &props, uncertain);
        assert_eq!(slot, expected);
    }
    let mut same = P::Explicit(norm("/repo/shared/Custom.targets"));
    record_override(
        &mut same,
        "../../shared/Custom.targets",
        &base,
        &base,
        &props,
        true,
    );
    assert_eq!(same, P::Explicit(norm("/repo/shared/Custom.targets")));
    let ex = P::Explicit(norm("/a.targets"));
    let props = BTreeMap::from([("emptyvar".into(), "".into())]);
    for (mut s, raw, want) in [
        (ex.clone(), "", P::Unresolved("<empty>".into())),
        (ex, "$(EmptyVar)", P::Unresolved("$(EmptyVar)".into())),
        (P::Auto, "", P::Auto),
        (P::Auto, "$(EmptyVar)", P::Auto),
    ] {
        record_override(&mut s, raw, &base, &base, &props, true);
        assert_eq!(s, want);
    }
}

#[test]
fn record_override_handles_filesystem_root_project_dir_and_empty_expansion() {
    let root = norm("/");
    let props = BTreeMap::from([("emptyvar".into(), "".into())]);
    let mut slot = P::Explicit(norm("/old.props"));
    record_override(&mut slot, "$(EmptyVar)", &root, &root, &props, false);
    assert_eq!(slot, P::Auto);
    record_override(
        &mut slot,
        "$(MSBuildProjectDirectory)Custom.props",
        &root,
        &root,
        &props,
        false,
    );
    assert_eq!(slot, P::Explicit(norm("/Custom.props")));
}

#[test]
fn static_parser_respects_props_ordering_missing_and_unresolved_overrides() {
    let root = norm("/repo");
    let custom_props = root.join("shared/Custom.props");
    let explicit = parse_project_static(
        &root.join("apps/Custom/Custom.csproj"),
        r#"<Project><PropertyGroup><DirectoryBuildPropsPath>$(MSBuildThisFileDirectory)../../shared/Custom.props</DirectoryBuildPropsPath></PropertyGroup><Import Project="Sdk.props" Sdk="Microsoft.NET.Sdk" /><Import Project="Sdk.targets" Sdk="Microsoft.NET.Sdk" /></Project>"#,
        std::slice::from_ref(&custom_props),
    );
    assert_eq!(
        explicit.directory_build_props_path,
        P::Explicit(custom_props)
    );

    let late = parse_project_static(
        &root.join("apps/Late/Late.csproj"),
        r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><DirectoryBuildPropsPath>../../shared/Custom.props</DirectoryBuildPropsPath></PropertyGroup></Project>"#,
        &[],
    );
    assert_eq!(late.directory_build_props_path, P::Auto);

    let missing = parse_project_static(
        &root.join("apps/Missing/Missing.csproj"),
        r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><DirectoryBuildTargetsPath>../../shared/DoesNotExist.targets</DirectoryBuildTargetsPath></PropertyGroup></Project>"#,
        &[],
    );
    assert_eq!(
        missing.directory_build_targets_path,
        P::Explicit(root.join("shared/DoesNotExist.targets"))
    );
    assert!(missing
        .skipped_imports
        .iter()
        .any(|m| m.contains("DoesNotExist.targets")));

    let dynamic = parse_project_static(
        &root.join("apps/Dynamic/Dynamic.csproj"),
        r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><DirectoryBuildTargetsPath>$(UnknownDir)/Dynamic.targets</DirectoryBuildTargetsPath></PropertyGroup></Project>"#,
        &[],
    );
    assert_eq!(
        dynamic.directory_build_targets_path,
        P::Unresolved("$(UnknownDir)/Dynamic.targets".into())
    );
    assert!(dynamic
        .skipped_imports
        .iter()
        .any(|m| m.contains("DirectoryBuildTargetsPath")));

    let dynamic_props = parse_project_static(
        &root.join("apps/DynamicProps/DynamicProps.csproj"),
        r#"<Project><PropertyGroup><DirectoryBuildPropsPath>$(UnknownDir)/Dynamic.props</DirectoryBuildPropsPath></PropertyGroup><Import Project="Sdk.props" Sdk="Microsoft.NET.Sdk" /></Project>"#,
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
    let mut facts = crate::codebase::dotnet::DotnetFactMap::default();
    for rel in [
        "apps/MissingOverride/MissingOverride.csproj",
        "apps/DynamicOverride/DynamicOverride.csproj",
    ] {
        let project = root.join(rel);
        let source = std::fs::read_to_string(&project).expect("saved fixture csproj");
        facts.projects.insert(
            project.clone(),
            parse_project_static(&project, &source, &all_files),
        );
    }
    let mut warnings = Vec::new();
    crate::tests::plan::dotnet_warnings::extend(&mut warnings, &root, &facts);
    for (file, needle) in [
        (
            "apps/MissingOverride/MissingOverride.csproj",
            "DoesNotExist.targets",
        ),
        (
            "apps/DynamicOverride/DynamicOverride.csproj",
            "DirectoryBuildTargetsPath",
        ),
    ] {
        assert!(warnings
            .iter()
            .any(|w| w.file == file && w.message.contains(needle)));
    }
}
