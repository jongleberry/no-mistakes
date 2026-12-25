use super::*;
use crate::codebase::dotnet::project_static::{parse_project_static, parse_with_sources};
use crate::codebase::dotnet::DirectoryBuildPath as P;
use crate::codebase::ts_source::{FileInventory, SourceStore};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn norm(path: &str) -> PathBuf {
    crate::codebase::dotnet::normalize_path(Path::new(path))
}

#[test]
fn skipped_import_invalidates_targets_override_and_keeps_auto_props() {
    let root = norm("/repo/apps/App");
    let facts = parse_project_static(
        &root.join("App.csproj"),
        r#"<Project Sdk="Microsoft.NET.Sdk">
            <PropertyGroup><DirectoryBuildTargetsPath>../../shared/Custom.targets</DirectoryBuildTargetsPath></PropertyGroup>
            <Import Project="Missing.props" />
          </Project>"#,
        &[],
    );
    assert_eq!(facts.directory_build_props_path, P::Auto);
    assert_eq!(
        facts.directory_build_targets_path,
        P::Unresolved("$(DirectoryBuildTargetsPath)".into())
    );
    assert!(facts
        .skipped_imports
        .iter()
        .any(|m| m.contains("Missing.props")));
    assert!(facts
        .skipped_imports
        .iter()
        .any(|m| m.contains("DirectoryBuildTargetsPath")));
}

#[test]
fn skipped_import_preserves_completed_props_and_allows_later_override() {
    let root = norm("/repo/apps/App");
    let custom_props = norm("/repo/shared/Custom.props");
    let b_targets = norm("/repo/shared/B.targets");
    let partial = parse_project_static(
        &root.join("App.csproj"),
        r#"<Project>
            <PropertyGroup><DirectoryBuildPropsPath>../../shared/Custom.props</DirectoryBuildPropsPath></PropertyGroup>
            <Import Project="Sdk.props" Sdk="Microsoft.NET.Sdk" />
            <PropertyGroup><DirectoryBuildTargetsPath>../../shared/A.targets</DirectoryBuildTargetsPath></PropertyGroup>
            <Import Project="Missing.props" />
            <Import Project="Sdk.targets" Sdk="Microsoft.NET.Sdk" />
          </Project>"#,
        std::slice::from_ref(&custom_props),
    );
    assert_eq!(
        partial.directory_build_props_path,
        P::Explicit(custom_props)
    );
    assert_eq!(
        partial.directory_build_targets_path,
        P::Unresolved("$(DirectoryBuildTargetsPath)".into())
    );

    let before_props = parse_project_static(
        &root.join("App.csproj"),
        r#"<Project>
            <PropertyGroup><DirectoryBuildPropsPath>../../shared/A.props</DirectoryBuildPropsPath></PropertyGroup>
            <Import Project="Missing.props" />
            <Import Project="Sdk.props" Sdk="Microsoft.NET.Sdk" />
          </Project>"#,
        &[],
    );
    assert_eq!(
        before_props.directory_build_props_path,
        P::Unresolved("$(DirectoryBuildPropsPath)".into())
    );

    let reassigned = parse_project_static(
        &root.join("App.csproj"),
        r#"<Project Sdk="Microsoft.NET.Sdk">
            <PropertyGroup><DirectoryBuildTargetsPath>../../shared/A.targets</DirectoryBuildTargetsPath></PropertyGroup>
            <Import Project="Missing.props" />
            <PropertyGroup><DirectoryBuildTargetsPath>../../shared/B.targets</DirectoryBuildTargetsPath></PropertyGroup>
          </Project>"#,
        std::slice::from_ref(&b_targets),
    );
    assert_eq!(
        reassigned.directory_build_targets_path,
        P::Explicit(b_targets)
    );
}

#[test]
fn malformed_imported_props_invalidates_pending_targets_override() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/msbuild-malformed-import"),
    );
    let broken = root.join("Broken.props");
    let custom_props = root.join("Custom.props");
    let project = root.join("App.csproj");
    let all_files = vec![project.clone(), broken.clone(), custom_props.clone()];
    let inventory_set = all_files.iter().map(PathBuf::as_path).collect();
    let store = SourceStore::new(Arc::new(FileInventory::from_paths(&all_files)));
    let xml = r#"<Project>
        <PropertyGroup><DirectoryBuildPropsPath>Custom.props</DirectoryBuildPropsPath></PropertyGroup>
        <Import Project="Sdk.props" Sdk="Microsoft.NET.Sdk" />
        <PropertyGroup><DirectoryBuildTargetsPath>A.targets</DirectoryBuildTargetsPath></PropertyGroup>
        <Import Project="Broken.props" />
        <Import Project="Sdk.targets" Sdk="Microsoft.NET.Sdk" />
      </Project>"#;
    let facts = parse_with_sources(&project, xml, &all_files, &inventory_set, Some(&store));
    assert_eq!(facts.directory_build_props_path, P::Explicit(custom_props));
    assert_eq!(
        facts.directory_build_targets_path,
        P::Unresolved("$(DirectoryBuildTargetsPath)".into())
    );
    assert!(facts.xml_error.is_none());
    assert!(facts.import_xml_errors.contains_key(&broken));
}

#[test]
fn skipped_import_without_override_leaves_auto_slots_unchanged() {
    let root = norm("/repo/apps/App");
    let facts = parse_project_static(
        &root.join("App.csproj"),
        r#"<Project Sdk="Microsoft.NET.Sdk"><Import Project="Missing.props" /></Project>"#,
        &[],
    );
    assert_eq!(facts.directory_build_props_path, P::Auto);
    assert_eq!(facts.directory_build_targets_path, P::Auto);
    assert!(!facts
        .skipped_imports
        .iter()
        .any(|m| m.contains("DirectoryBuildTargetsPath")));
}

#[test]
fn saved_skipped_after_override_fixture_reports_both_reasons() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/codebase-analysis/dotnet-directory-build-overrides/fixture"),
    );
    let all_files = crate::codebase::ts_source::discover_files(&root, &[]);
    let project = root.join("apps/SkippedAfterOverride/SkippedAfterOverride.csproj");
    let source = std::fs::read_to_string(&project).expect("saved fixture csproj");
    let mut facts = crate::codebase::dotnet::DotnetFactMap::default();
    facts.projects.insert(
        project.clone(),
        parse_project_static(&project, &source, &all_files),
    );
    let mut warnings = Vec::new();
    crate::tests::plan::dotnet_warnings::extend(&mut warnings, &root, &facts);
    assert!(warnings.iter().any(|w| {
        w.file == "apps/SkippedAfterOverride/SkippedAfterOverride.csproj"
            && w.message.contains("Missing.props")
            && w.message.contains("DirectoryBuildTargetsPath")
    }));
}

#[test]
fn repeated_skipped_import_in_properties_phase_still_invalidates_explicit_slot() {
    let dir = norm("/repo/apps/App");
    let mut metadata = super::super::Metadata::default();
    let mut files = BTreeSet::new();
    let inventory_set = crate::fx::FxHashSet::default();
    let mut items = Items {
        metadata: &mut metadata,
        directory: &dir,
        inventory: &[],
        inventory_set: &inventory_set,
        sources: None,
        files: &mut files,
        defaults: BTreeSet::new(),
        seen: BTreeMap::new(),
        properties: BTreeMap::new(),
        import_resolutions: Vec::new(),
        import_at: 0,
        import_targets: Vec::new(),
        import_target_at: 0,
        props: Some(true),
        targets: Some(true),
        props_path: P::Auto,
        targets_path: P::Auto,
        packages: Some(true),
        manage_central_versions: None,
        defaults_unproven: false,
        item_operations: 0,
        setting_operations: 0,
        package_references: BTreeSet::new(),
        global_package_references: BTreeSet::new(),
        unresolved_package_references: BTreeSet::new(),
        unresolved_global_package_references: BTreeSet::new(),
    };
    items.note_skipped_import(Path::new("Missing.props"), "missing", Phase::Properties);
    items.targets_path = P::Explicit(dir.join("A.targets"));
    items.note_skipped_import(Path::new("Missing.props"), "missing", Phase::Properties);
    assert_eq!(
        items.targets_path,
        P::Unresolved("$(DirectoryBuildTargetsPath)".into())
    );
}
