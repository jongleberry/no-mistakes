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
fn collects_additional_files_and_default_xaml_inputs() {
    let root = normalize_path(&fixture());
    let project = root.join("tests/InputItems.Tests/InputItems.Tests.csproj");
    let additional = root.join("tests/InputItems.Tests/messages.txt");
    let kept = root.join("tests/InputItems.Tests/Views/Kept.xaml");
    let removed = root.join("tests/InputItems.Tests/Views/Removed.xaml");
    let source = std::fs::read_to_string(&project).unwrap();
    let facts = parse_project_static(
        &project,
        &source,
        &[additional.clone(), kept.clone(), removed.clone()],
    );

    assert!(facts.build_inputs.contains(&additional));
    assert!(facts.build_inputs.contains(&kept));
    assert!(!facts.build_inputs.contains(&removed));
}

#[test]
fn widens_unresolved_input_includes_without_bin_obj_or_exclusions() {
    let root = normalize_path(&fixture());
    let project = root.join("tests/InputItemsDynamic.Tests/InputItemsDynamic.Tests.csproj");
    let keep = root.join("tests/InputItemsDynamic.Tests/keep.txt");
    let excluded = root.join("tests/InputItemsDynamic.Tests/excluded.txt");
    let generated = root.join("tests/InputItemsDynamic.Tests/obj/generated.txt");
    let source = std::fs::read_to_string(&project).unwrap();
    let facts = parse_project_static(
        &project,
        &source,
        &[keep.clone(), excluded.clone(), generated.clone()],
    );

    assert!(facts.build_inputs.contains(&keep));
    assert!(!facts.build_inputs.contains(&excluded));
    assert!(!facts.build_inputs.contains(&generated));
}

#[test]
fn ignores_unreadable_input_removes() {
    let root = normalize_path(&fixture());
    let project =
        root.join("tests/InputItemsRemoveUnknown.Tests/InputItemsRemoveUnknown.Tests.csproj");
    let input = root.join("tests/InputItemsRemoveUnknown.Tests/messages.txt");
    let source = std::fs::read_to_string(&project).unwrap();
    let facts = parse_project_static(&project, &source, std::slice::from_ref(&input));

    assert!(facts.build_inputs.contains(&input));
}

#[test]
fn ignores_unreadable_input_excludes() {
    let root = normalize_path(&fixture());
    let project =
        root.join("tests/InputItemsExcludeUnknown.Tests/InputItemsExcludeUnknown.Tests.csproj");
    let input = root.join("tests/InputItemsExcludeUnknown.Tests/keep.txt");
    let other = root.join("tests/InputItemsExcludeUnknown.Tests/other.txt");
    let source = std::fs::read_to_string(&project).unwrap();
    let facts = parse_project_static(&project, &source, &[input.clone(), other.clone()]);

    assert!(facts.build_inputs.contains(&input));
    assert!(facts.build_inputs.contains(&other));
}

#[test]
fn honors_disabled_default_xaml_items() {
    let root = normalize_path(&fixture());
    let project = root.join("tests/InputItemsDisabled.Tests/InputItemsDisabled.Tests.csproj");
    let xaml = root.join("tests/InputItemsDisabled.Tests/Views/Disabled.xaml");
    let source = std::fs::read_to_string(&project).unwrap();
    let facts = parse_project_static(&project, &source, std::slice::from_ref(&xaml));

    assert!(!facts.build_inputs.contains(&xaml));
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
    let all_files = [project.clone(), retained.clone(), targets];
    let inventory_set = all_files.iter().map(PathBuf::as_path).collect();
    let facts = super::super::project_static::parse_with_sources(
        &project,
        &source,
        &all_files,
        &inventory_set,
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
    let all_files = [project.clone(), retained.clone()];
    let inventory_set = all_files.iter().map(PathBuf::as_path).collect();
    let facts = super::super::project_static::parse_with_sources(
        &project,
        concat!(
            "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
            "  <PropertyGroup Condition=\"one\" Condition=\"two\">\n",
            "  </PropertyGroup>\n",
            "</Project>\n",
        ),
        &all_files,
        &inventory_set,
        None,
    );

    assert!(facts.compile_files.contains(&retained));
    assert!(facts.speculative_files.contains(&retained));
    assert!(facts.widened_compile_files.contains(&retained));
}

fn saved_plan(name: &str) -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan")
            .join(name),
    )
}

fn files_under(root: &Path) -> Vec<PathBuf> {
    crate::codebase::ts_source::discover_visible_paths(root)
        .into_iter()
        .map(|path| normalize_path(&path))
        .collect()
}

fn parse_saved(root: &Path, project: &Path) -> super::super::DotnetProjectFacts {
    let source = std::fs::read_to_string(project).unwrap();
    parse_project_static(project, &source, &files_under(root))
}

#[test]
fn unresolved_directory_prefix_does_not_keep_sibling_directories() {
    let root = saved_plan("msbuild-include-boundaries");
    let facts = parse_saved(&root, &root.join("directory/Directory.csproj"));
    assert!(facts
        .compile_files
        .contains(&root.join("linked/InsideTests.cs")));
    assert!(facts
        .compile_files
        .contains(&root.join("linked/SuiteTests.cs")));
    assert!(!facts
        .compile_files
        .contains(&root.join("linked-old/OtherTests.cs")));
    assert!(facts
        .unresolved_compile_includes
        .iter()
        .any(|include| include.contains("$(Sources)")));
}

#[test]
fn unresolved_partial_component_keeps_only_that_component() {
    let root = saved_plan("msbuild-include-boundaries");
    let facts = parse_saved(&root, &root.join("partial/Partial.csproj"));
    assert!(facts
        .compile_files
        .contains(&root.join("linked/SuiteTests.cs")));
    assert!(!facts
        .compile_files
        .contains(&root.join("linked/InsideTests.cs")));
    assert!(!facts
        .compile_files
        .contains(&root.join("linked-old/OtherTests.cs")));
}

#[test]
fn expanded_include_list_keeps_entries_outside_the_project() {
    let root = saved_plan("msbuild-include-boundaries");
    let facts = parse_saved(&root, &root.join("list/List.csproj"));
    assert!(facts.compile_files.contains(&root.join("linked/First.cs")));
    assert!(facts
        .compile_files
        .contains(&root.join("other/SecondTests.cs")));
    assert!(!facts
        .compile_files
        .contains(&root.join("list/NotListed.cs")));
    assert!(!facts
        .compile_files
        .contains(&root.join("linked/InsideTests.cs")));
    assert!(facts.unresolved_compile_includes.is_empty());
}

#[test]
fn skipped_imports_name_the_path_and_reason() {
    let root = saved_plan("msbuild-skipped-imports");
    let missing = parse_saved(&root, &root.join("missing/Missing.csproj"));
    assert!(missing
        .compile_files
        .contains(&root.join("missing/Kept.cs")));
    assert!(missing.skipped_imports.iter().any(|message| {
        message.contains("missing.props") && message.contains("file inventory")
    }));

    let unreadable = parse_saved(&root, &root.join("unreadable/Unreadable.csproj"));
    assert!(unreadable
        .compile_files
        .contains(&root.join("unreadable/Kept.cs")));
    assert!(unreadable.skipped_imports.iter().any(|message| {
        message.contains("Broken.props") && message.contains("could not be read")
    }));

    let cap = parse_saved(&root, &root.join("cap/Cap.csproj"));
    assert!(cap.compile_files.contains(&root.join("cap/Kept.cs")));
    assert!(!cap
        .compile_files
        .contains(&root.join("cap-linked/HiddenTests.cs")));
    assert!(cap
        .skipped_imports
        .iter()
        .any(|message| { message.contains("props/65.props") && message.contains("visit cap") }));
}

#[test]
fn wildcard_directory_prefix_rejects_sibling_directories() {
    let root = normalize_path(Path::new("/repo/app"));
    let inside = normalize_path(Path::new("/repo/linked/Cases/SuiteTests.cs"));
    let sibling = normalize_path(Path::new("/repo/linked/Cases-old/SuiteTests.cs"));
    let facts = parse_project_static(
        &root.join("App.csproj"),
        r#"<Project><ItemGroup><Compile Include="../linked/Cases/**/Suite$(Flavor).cs" /></ItemGroup></Project>"#,
        &[inside.clone(), sibling.clone()],
    );
    assert!(facts.compile_files.contains(&inside));
    assert!(!facts.compile_files.contains(&sibling));
}

#[test]
fn duplicate_import_upgrade_keeps_intervening_members() {
    let root = saved_plan("msbuild-duplicate-import-position");
    let facts = parse_saved(&root, &root.join("z/Tests.csproj"));
    assert!(facts
        .compile_files
        .contains(&root.join("linked/SuiteTests.cs")));
    assert!(facts
        .compile_files
        .contains(&root.join("z/InheritedTests.cs")));
}

#[test]
fn later_property_group_wins_over_an_earlier_removal() {
    let root = normalize_path(Path::new("/repo/app"));
    let smoke = root.join("SmokeTests.cs");
    let generated = root.join("GeneratedTests.cs");
    let facts = parse_project_static(
        &root.join("App.csproj"),
        r#"<Project>
            <PropertyGroup><Omit>SmokeTests.cs</Omit></PropertyGroup>
            <ItemGroup>
              <Compile Include="SmokeTests.cs" />
              <Compile Include="GeneratedTests.cs" />
              <Compile Remove="$(Omit)" />
            </ItemGroup>
            <PropertyGroup><Omit>GeneratedTests.cs</Omit></PropertyGroup>
          </Project>"#,
        &[smoke.clone(), generated.clone()],
    );
    assert!(facts.compile_files.contains(&smoke));
    assert!(!facts.compile_files.contains(&generated));
}

#[test]
fn skipped_import_does_not_apply_an_earlier_property_removal() {
    let root = normalize_path(Path::new("/repo/app"));
    let smoke = root.join("SmokeTests.cs");
    let facts = parse_project_static(
        &root.join("App.csproj"),
        r#"<Project>
            <PropertyGroup><Omit>SmokeTests.cs</Omit></PropertyGroup>
            <Import Project="missing.props" />
            <ItemGroup>
              <Compile Include="SmokeTests.cs" />
              <Compile Remove="$(Omit)" />
            </ItemGroup>
          </Project>"#,
        std::slice::from_ref(&smoke),
    );
    assert!(facts.compile_files.contains(&smoke));
    assert!(facts.skipped_imports.iter().any(|message| {
        message.contains("missing.props") && message.contains("file inventory")
    }));
}

#[test]
fn partial_list_keeps_entries_from_a_known_property() {
    let root = normalize_path(Path::new("/repo/app"));
    let second = normalize_path(Path::new("/repo/other/SecondTests.cs"));
    let first = normalize_path(Path::new("/repo/linked/First.cs"));
    let facts = parse_project_static(
        &root.join("App.csproj"),
        r#"<Project>
            <PropertyGroup>
              <OptionalSources>First.cs;../other/SecondTests.cs</OptionalSources>
            </PropertyGroup>
            <ItemGroup>
              <Compile Include="../linked/$(OptionalSources);$(GeneratedSources)" />
            </ItemGroup>
          </Project>"#,
        &[first.clone(), second.clone()],
    );
    assert!(facts.compile_files.contains(&first));
    assert!(facts.compile_files.contains(&second));
    assert!(facts
        .unresolved_compile_includes
        .iter()
        .any(|include| include.contains("$(GeneratedSources)")));
}
