use super::super::normalize_path;
use super::super::project_static::parse_project_static;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/dotnet-static-project-items/fixture")
}

#[test]
fn merges_default_linked_and_removed_compile_items() {
    let root = normalize_path(&fixture());
    let project = root.join("tests/Linked.Tests/Linked.Tests.csproj");
    let local = root.join("tests/Linked.Tests/LocalTests.cs");
    let removed = root.join("tests/Linked.Tests/RemovedTests.cs");
    let readded = root.join("tests/Linked.Tests/ReaddedTests.cs");
    let built = root.join("tests/Linked.Tests/bin/BuiltTests.cs");
    let generated = root.join("tests/Linked.Tests/obj/GeneratedTests.cs");
    let linked = root.join("src/Shared.cs");
    let source = std::fs::read_to_string(&project).unwrap();
    let facts = parse_project_static(
        &project,
        &source,
        &[
            local.clone(),
            removed.clone(),
            readded.clone(),
            built.clone(),
            generated.clone(),
            linked.clone(),
        ],
    );

    assert_eq!(
        facts.compile_files,
        BTreeSet::from([local, readded, generated, linked])
    );
    assert!(!facts.compile_files.contains(&removed));
    assert!(!facts.compile_files.contains(&built));
    assert_eq!(
        facts.project_references,
        BTreeSet::from([root.join("src/A.csproj"), root.join("src/B.csproj")])
    );
}

#[test]
fn honors_disabled_default_compile_items() {
    let root = normalize_path(&fixture());
    let project = root.join("tests/Explicit.Tests/Explicit.Tests.csproj");
    let local = root.join("tests/Explicit.Tests/ExcludedByDefault.cs");
    let linked = root.join("src/Shared.cs");
    let source = std::fs::read_to_string(&project).unwrap();
    let facts = parse_project_static(&project, &source, &[local.clone(), linked.clone()]);

    assert_eq!(facts.compile_files, BTreeSet::from([linked]));
    assert!(!facts.compile_files.contains(&local));
}

#[test]
fn honors_disabled_default_items() {
    let root = normalize_path(&fixture());
    let project = root.join("tests/AllDefaultsDisabled.Tests/AllDefaultsDisabled.Tests.csproj");
    let local = root.join("tests/AllDefaultsDisabled.Tests/ExcludedByDefault.cs");
    let source = std::fs::read_to_string(&project).unwrap();
    let facts = parse_project_static(&project, &source, std::slice::from_ref(&local));

    assert!(facts.compile_files.is_empty());
}

#[test]
fn uses_the_last_compile_specific_default_override() {
    let root = normalize_path(&fixture());
    let project = root.join("tests/CompileOverride.Tests/CompileOverride.Tests.csproj");
    let local = root.join("tests/CompileOverride.Tests/IncludedByOverride.cs");
    let source = std::fs::read_to_string(&project).unwrap();
    let facts = parse_project_static(&project, &source, std::slice::from_ref(&local));

    assert_eq!(facts.compile_files, BTreeSet::from([local]));
}

#[test]
fn keeps_legacy_project_compile_items_explicit() {
    let root = normalize_path(&fixture());
    let project = root.join("tests/Legacy.Tests/Legacy.Tests.csproj");
    let local = root.join("tests/Legacy.Tests/NotExplicitlyCompiled.cs");
    let linked = root.join("src/Shared.cs");
    let source = std::fs::read_to_string(&project).unwrap();
    let facts = parse_project_static(&project, &source, &[local.clone(), linked.clone()]);

    assert_eq!(facts.compile_files, BTreeSet::from([linked]));
    assert!(!facts.compile_files.contains(&local));
}

#[test]
fn recognizes_explicit_sdk_imports() {
    let root = normalize_path(&fixture());
    let project = root.join("tests/ImportedSdk.Tests/ImportedSdk.Tests.csproj");
    let local = root.join("tests/ImportedSdk.Tests/ImportedByDefault.cs");
    let source = std::fs::read_to_string(&project).unwrap();
    let facts = parse_project_static(&project, &source, std::slice::from_ref(&local));

    assert_eq!(facts.compile_files, BTreeSet::from([local]));
}

#[test]
fn ignores_commented_default_item_opt_outs() {
    let root = normalize_path(&fixture());
    let project = root.join("tests/CommentedDefaults.Tests/CommentedDefaults.Tests.csproj");
    let local = root.join("tests/CommentedDefaults.Tests/IncludedByDefault.cs");
    let source = std::fs::read_to_string(&project).unwrap();
    let facts = parse_project_static(&project, &source, std::slice::from_ref(&local));

    assert_eq!(facts.compile_files, BTreeSet::from([local]));
}

#[test]
fn retains_compile_items_with_conditional_removals() {
    let root = normalize_path(&fixture());
    let project = root.join("tests/ConditionalRemove.Tests/ConditionalRemove.Tests.csproj");
    let local = root.join("tests/ConditionalRemove.Tests/RetainedConservatively.cs");
    let grouped = root.join("tests/ConditionalRemove.Tests/RetainedFromConditionalGroup.cs");
    let source = std::fs::read_to_string(&project).unwrap();
    let facts = parse_project_static(&project, &source, &[local.clone(), grouped.clone()]);

    assert_eq!(facts.compile_files, BTreeSet::from([local, grouped]));
}

#[test]
fn ignores_default_item_opt_outs_in_conditional_property_groups() {
    let root = normalize_path(&fixture());
    let project = root.join("tests/ConditionalProperties.Tests/ConditionalProperties.Tests.csproj");
    let local = root.join("tests/ConditionalProperties.Tests/IncludedInDebug.cs");
    let source = std::fs::read_to_string(&project).unwrap();
    let facts = parse_project_static(&project, &source, std::slice::from_ref(&local));

    assert_eq!(facts.compile_files, BTreeSet::from([local]));
}

#[test]
fn resolve_msbuild_path_handles_backslashes_parent_relative_and_absolute_paths() {
    let base = if cfg!(windows) {
        Path::new(r"C:\repo\src\App")
    } else {
        Path::new("/repo/src/App")
    };
    let abs = if cfg!(windows) {
        r"C:\outside\Shared.csproj"
    } else {
        "/outside/Shared.csproj"
    };
    assert_eq!(
        super::super::resolve_msbuild_path(base, r"Nested\Item.cs"),
        base.join("Nested").join("Item.cs")
    );
    assert_eq!(
        super::super::resolve_msbuild_path(base, r"..\Shared\Shared.csproj"),
        normalize_path(&base.join("../Shared/Shared.csproj"))
    );
    assert_eq!(
        super::super::resolve_msbuild_path(base, abs),
        normalize_path(Path::new(abs))
    );
    if cfg!(windows) {
        assert_eq!(
            super::super::resolve_msbuild_path(
                Path::new(r"\\?\C:\repo"),
                r"C:\repo\tests\App.Tests.csproj"
            ),
            PathBuf::from(r"C:\repo\tests\App.Tests.csproj")
        );
    } else {
        assert_eq!(
            super::super::resolve_msbuild_path(base, r"/work/repo/dotnet-clients\App.sln"),
            PathBuf::from("/work/repo/dotnet-clients/App.sln")
        );
    }
}

#[test]
fn inferred_compile_paths_match_when_backslash_escaping_is_disabled() {
    let root = fixture().join("../../compile-patterns/checks/Specs");
    for name in ["Clock[net8].cs", "Clock[open.cs"] {
        assert!(root.join(name).is_file());
        let pattern = crate::codebase::test_discovery::literal_path_glob(name);
        let matcher = globset::GlobBuilder::new(&pattern)
            .backslash_escape(false)
            .build()
            .unwrap()
            .compile_matcher();
        assert!(matcher.is_match(name));
        assert!(!matcher.is_match("Clock8.cs"));
    }
}

#[test]
fn missing_import_source_retains_default_candidates() {
    let root = normalize_path(&fixture());
    let project = root.join("tests/MissingImport.Tests/MissingImport.Tests.csproj");
    let retained = root.join("tests/MissingImport.Tests/Retained.cs");
    let targets = root.join("tests/MissingImport.Tests/Directory.Build.targets");
    let source = std::fs::read_to_string(&project).unwrap();
    let sources = crate::codebase::ts_source::SourceStore::new(std::sync::Arc::new(
        crate::codebase::ts_source::FileInventory::from_paths(&[]),
    ));
    let facts = super::super::project_static::parse_with_sources(
        &project,
        &source,
        &[project.clone(), retained.clone(), targets],
        Some(&sources),
    );

    assert!(facts.compile_files.contains(&retained));
    assert!(facts.speculative_files.contains(&retained));
    assert!(facts.widened_compile_files.contains(&retained));
}

#[test]
fn malformed_project_retains_default_candidate_uncertainty() {
    let root = normalize_path(&fixture());
    let project = root.join("tests/MissingImport.Tests/MissingImport.Tests.csproj");
    let retained = root.join("tests/MissingImport.Tests/Retained.cs");
    let facts = super::super::project_static::parse_with_sources(
        &project,
        concat!(
            "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
            "  <PropertyGroup Condition=\"one\" Condition=\"two\">\n",
            "  </PropertyGroup>\n",
            "</Project>\n",
        ),
        &[project.clone(), retained.clone()],
        None,
    );

    assert!(facts.compile_files.contains(&retained));
    assert!(facts.speculative_files.contains(&retained));
    assert!(facts.widened_compile_files.contains(&retained));
}
