use super::super::normalize_path;
use super::parse_project_static;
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
