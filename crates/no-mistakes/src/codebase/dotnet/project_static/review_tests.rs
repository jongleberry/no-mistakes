use super::super::normalize_path;
use super::parse_project_static;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn saved_plan(name: &str) -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan")
            .join(name),
    )
}

fn parse_saved(root: &Path, project: &Path) -> super::super::DotnetProjectFacts {
    let source = std::fs::read_to_string(project).unwrap();
    let files: Vec<_> = crate::codebase::ts_source::discover_visible_paths(root)
        .into_iter()
        .map(|path| normalize_path(&path))
        .collect();
    parse_project_static(project, &source, &files)
}

#[test]
fn circular_imports_keep_the_project_compile_item() {
    let root = saved_plan("msbuild-import-cycle");
    let facts = parse_saved(&root, &root.join("App/App.csproj"));
    assert!(facts
        .compile_files
        .contains(&root.join("App/SmokeTests.cs")));
}

#[test]
fn earlier_directory_build_props_survives_a_later_switch() {
    let root = saved_plan("sdk-import-order");
    let facts = parse_saved(&root, &root.join("implicit/Early.csproj"));
    assert!(facts.compile_files.contains(&root.join("Props.cs")));
    assert!(facts.compile_files.contains(&root.join("Targets.cs")));
    // Default items are added after Directory.Build.props, so its removal of
    // Early.cs does not survive. The later targets import still drops Local.cs.
    assert!(facts
        .compile_files
        .contains(&root.join("implicit/Early.cs")));
    assert!(!facts
        .compile_files
        .contains(&root.join("implicit/Local.cs")));
}

#[test]
fn target_property_does_not_erase_an_evaluation_include() {
    let root = normalize_path(Path::new("/repo/app"));
    let smoke = normalize_path(Path::new("/repo/shared/SmokeTests.cs"));
    let facts = parse_project_static(
        &root.join("App.csproj"),
        r#"<Project>
            <PropertyGroup><LinkedTests>../shared/SmokeTests.cs</LinkedTests></PropertyGroup>
            <ItemGroup><Compile Include="$(LinkedTests)" /></ItemGroup>
            <Target Name="Pack">
              <PropertyGroup><LinkedTests>../staging/Other.cs</LinkedTests></PropertyGroup>
            </Target>
          </Project>"#,
        std::slice::from_ref(&smoke),
    );
    assert!(facts.compile_files.contains(&smoke));
    assert!(facts.unresolved_compile_includes.is_empty());
}

#[test]
fn skipped_import_after_a_removal_restores_possible_membership() {
    let root = normalize_path(Path::new("/repo/app"));
    let smoke = root.join("SmokeTests.cs");
    let facts = parse_project_static(
        &root.join("App.csproj"),
        r#"<Project>
            <ItemGroup>
              <Compile Include="SmokeTests.cs" />
              <Compile Remove="SmokeTests.cs" />
            </ItemGroup>
            <Import Project="Generated.targets" />
          </Project>"#,
        std::slice::from_ref(&smoke),
    );
    assert!(facts.compile_files.contains(&smoke));
    assert!(facts.skipped_imports.iter().any(|message| {
        message.contains("Generated.targets") && message.contains("file inventory")
    }));
}

#[test]
fn skipped_import_invalidates_the_targets_switch() {
    let root = saved_plan("msbuild-skipped-switch");
    let disabled = parse_saved(&root, &root.join("disabled/Disabled.csproj"));
    assert!(disabled
        .compile_files
        .contains(&root.join("disabled/LinkedTests.cs")));
    let removal = parse_saved(&root, &root.join("removal/Removal.csproj"));
    assert!(removal
        .compile_files
        .contains(&root.join("removal/SmokeTests.cs")));
    let later = parse_saved(&root, &root.join("later/Later.csproj"));
    assert!(!later.compile_files.contains(&root.join("OutsideTests.cs")));
}

#[test]
fn explicit_sdk_targets_import_keeps_default_compile_items() {
    let root = normalize_path(Path::new("/repo/app"));
    let smoke = root.join("SmokeTests.cs");
    let facts = parse_project_static(
        &root.join("App.csproj"),
        r#"<Project>
            <Sdk Name="Microsoft.NET.Sdk" />
            <Import Project="Sdk.targets" Sdk="Other.Sdk" />
          </Project>"#,
        std::slice::from_ref(&smoke),
    );
    assert!(facts.compile_files.contains(&smoke));
}

#[test]
fn static_fallback_replays_property_pass_import_targets_for_reassigned_properties() {
    for name in [
        "dotnet-nuget-reassigned-import-property",
        "dotnet-nuget-reassigned-get-path-above",
    ] {
        let root = normalize_path(
            &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../test-cases/rules/forbidden-dependencies/fixture")
                .join(name),
        );
        let facts = parse_saved(&root, &root.join("src/App/App.csproj"));
        assert_eq!(
            facts.package_references,
            BTreeSet::from(["Legacy.Json".to_string()]),
            "{name}"
        );
        assert!(facts.skipped_imports.is_empty(), "{name}");
    }
}

#[test]
fn static_fallback_reports_explicit_custom_sdk_import_as_skipped() {
    let root = normalize_path(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/forbidden-dependencies/fixture/dotnet-nuget-explicit-sdk-import",
    ));
    let facts = parse_saved(&root, &root.join("src/App/App.csproj"));
    assert!(facts.skipped_imports.iter().any(|msg| {
        msg.contains("dependencies.targets")
            && msg.contains("Custom.Sdk")
            && msg.contains("cannot be inspected statically")
    }));
}

#[test]
fn collect_dotnet_facts_builds_inventory_index_once_across_projects() {
    use crate::codebase::dotnet::{
        collect_dotnet_facts_with_sources, inventory_counter, DotnetConfigProject,
    };
    let root = saved_plan("dotnet-static-dependencies/fixture");
    let files: Vec<_> = crate::codebase::ts_source::discover_visible_paths(&root)
        .into_iter()
        .map(|path| normalize_path(&path))
        .collect();
    let projects = vec![
        DotnetConfigProject {
            name: "web".to_string(),
            project: "apps/team/WebApp/WebApp.csproj".to_string(),
            include: Vec::new(),
            exclude: Vec::new(),
            test: false,
        },
        DotnetConfigProject {
            name: "opt-out".to_string(),
            project: "apps/team/OptOutApp/OptOutApp.csproj".to_string(),
            include: Vec::new(),
            exclude: Vec::new(),
            test: false,
        },
    ];
    inventory_counter::begin(&root);
    let facts = collect_dotnet_facts_with_sources(&root, &files, &projects, None);
    let build_count = inventory_counter::finish(&root);
    assert_eq!(facts.projects.len(), 2);
    assert_eq!(build_count, 1);
}

#[test]
fn unreadable_copy_owner_reports_failure_and_keeps_readable_projects() {
    use crate::codebase::ts_source::{FileInventory, MsbuildError, SourceStore};

    let root = saved_plan("dotnet-auto-data");
    let missing = root.join("Missing.Tests.csproj");
    let menu = root.join("Menu.Tests/Menu.Tests.csproj");
    let changed = root.join("Menu.Tests/large.json");
    // The first project disappeared between taking the inventory and reading it.
    let files = [
        missing.clone(),
        menu.clone(),
        root.join("Menu.Tests/MenuTests.cs"),
        changed.clone(),
    ];
    let sources = SourceStore::new(std::sync::Arc::new(FileInventory::from_paths(&files)));
    let mut facts = super::super::DotnetFactMap::default();
    facts.discover_copy_owners(&files, std::slice::from_ref(&changed), &sources, |_| true);

    assert!(facts.failed_projects.contains(&missing));
    assert!(sources.msbuild_errors().any(|error| matches!(
        error,
        MsbuildError::Project { path, reason }
            if path == missing && reason.contains("Cannot read project copy items")
    )));
    assert!(facts.projects.is_empty());
    let owners = &facts.discovered_copy_owners;
    assert_eq!(owners.len(), 1);
    assert_eq!(owners[0].project_path, menu);
    assert!(owners[0].copied_files.contains(&changed));
}

#[test]
fn build_input_discovery_keeps_unconfigured_test_owners() {
    use crate::codebase::ts_source::{FileInventory, SourceStore};

    let root = saved_plan("dotnet-input-owners");
    let files: Vec<_> = crate::codebase::ts_source::discover_visible_paths(&root)
        .into_iter()
        .map(|path| normalize_path(&path))
        .collect();
    let sources = SourceStore::new(std::sync::Arc::new(FileInventory::from_paths(&files)));
    for changed in ["shared.json", "Ui.Tests/App.xaml", "Ui.Tests/Custom.xaml"] {
        let mut facts = super::super::DotnetFactMap::default();
        facts.discover_copy_owners(&files, &[root.join(changed)], &sources, |file| {
            file.ends_with("UiTests.cs")
        });
        let owners = &facts.discovered_copy_owners;
        assert_eq!(owners.len(), 1, "{changed}");
        assert_eq!(
            owners[0].project_path,
            root.join("Ui.Tests/Ui.Tests.csproj")
        );
        assert!(!owners[0]
            .build_inputs
            .contains(&root.join("Ui.Tests/View.xaml")));
    }
}

#[test]
fn build_input_defaults_keep_distinct_xaml_memberships() {
    let root = saved_plan("dotnet-input-owners");
    for name in ["Pages", "Mobile"] {
        let dir = root.join(name);
        let facts = parse_saved(&root, &dir.join(format!("{name}.csproj")));
        assert!(
            facts.build_inputs.contains(&dir.join("View.xaml")),
            "{name}"
        );
        assert!(
            !facts.build_inputs.contains(&dir.join("App.xaml")),
            "{name}"
        );
    }
}
