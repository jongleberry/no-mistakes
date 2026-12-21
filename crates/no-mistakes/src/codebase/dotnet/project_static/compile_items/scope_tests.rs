use super::{classify_scope, Scope};
use crate::codebase::dotnet::project_static::{parse_project_static, parse_with_sources};
use crate::codebase::dotnet::DirectoryBuildPath as P;
use crate::codebase::ts_source::{FileInventory, SourceStore};
use roxmltree::Document;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn classify_scope_distinguishes_active_uncertain_and_literal_false() {
    let doc = Document::parse(
        r#"<Project>
            <PropertyGroup><Active /></PropertyGroup>
            <PropertyGroup Condition="'$(X)' == '1'"><Uncertain /></PropertyGroup>
            <PropertyGroup Condition=" false "><DisabledWithInner Condition="'$(X)' == '1'" /></PropertyGroup>
            <Target Name="Build"><InTarget /></Target>
            <Choose><Otherwise><InChoose /></Otherwise></Choose>
          </Project>"#,
    )
    .expect("valid xml");
    let find = |tag: &str| {
        doc.descendants()
            .find(|n| n.is_element() && n.tag_name().name() == tag)
            .expect("node")
    };
    assert_eq!(classify_scope(find("Active")), Scope::Active);
    assert_eq!(classify_scope(find("Uncertain")), Scope::Uncertain);
    assert_eq!(classify_scope(find("DisabledWithInner")), Scope::Disabled);
    assert_eq!(classify_scope(find("InTarget")), Scope::Uncertain);
    assert_eq!(classify_scope(find("InChoose")), Scope::Uncertain);
}

#[test]
fn saved_disabled_and_conditional_after_override_fixtures_behave_distinctly() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/codebase-analysis/dotnet-directory-build-overrides/fixture"),
    );
    let all_files = crate::codebase::ts_source::discover_files(&root, &[]);
    let disabled = root.join("apps/DisabledAfterOverride/DisabledAfterOverride.csproj");
    let conditional = root.join("apps/ConditionalAfterOverride/ConditionalAfterOverride.csproj");
    let disabled_source = std::fs::read_to_string(&disabled).expect("disabled fixture csproj");
    let conditional_source =
        std::fs::read_to_string(&conditional).expect("conditional fixture csproj");
    let disabled_facts = parse_project_static(&disabled, &disabled_source, &all_files);
    let conditional_facts = parse_project_static(&conditional, &conditional_source, &all_files);

    assert_eq!(
        disabled_facts.directory_build_targets_path,
        P::Explicit(root.join("shared/Custom.targets"))
    );
    assert!(disabled_facts.skipped_imports.is_empty());
    assert!(disabled_facts
        .compile_files
        .contains(&root.join("apps/DisabledAfterOverride/Program.cs")));

    assert_eq!(
        conditional_facts.directory_build_targets_path,
        P::Unresolved("$(DirectoryBuildTargetsPath)".into())
    );
    let mut facts = crate::codebase::dotnet::DotnetFactMap::default();
    facts.projects.insert(disabled, disabled_facts);
    facts.projects.insert(conditional, conditional_facts);
    let mut warnings = Vec::new();
    crate::tests::plan::dotnet_warnings::extend(&mut warnings, &root, &facts);
    assert!(!warnings
        .iter()
        .any(|w| w.file == "apps/DisabledAfterOverride/DisabledAfterOverride.csproj"));
    assert!(warnings.iter().any(|w| {
        w.file == "apps/ConditionalAfterOverride/ConditionalAfterOverride.csproj"
            && w.message.contains("Missing.props")
            && w.message.contains("DirectoryBuildTargetsPath")
    }));
}

#[test]
fn literal_false_scopes_skip_imports_properties_and_items_while_uncertain_conditions_remain() {
    let fixture = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/dotnet-static-dependencies/fixture/shared"),
    );
    let kept = fixture.join("Kept.cs");
    let skipped = fixture.join("Skipped.cs");
    let active_props = fixture.join("shared-deps.props");
    let custom_targets = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/codebase-analysis/dotnet-directory-build-overrides/fixture/shared/Base.targets"),
    );
    let all_files = vec![
        kept.clone(),
        skipped.clone(),
        active_props.clone(),
        custom_targets.clone(),
    ];
    let inventory_set = all_files.iter().map(PathBuf::as_path).collect();
    let store = SourceStore::new(Arc::new(FileInventory::from_paths(&all_files)));
    let xml = r#"<Project Sdk="Microsoft.NET.Sdk">
        <PropertyGroup>
          <DirectoryBuildTargetsPath>../../../../codebase-analysis/dotnet-directory-build-overrides/fixture/shared/Base.targets</DirectoryBuildTargetsPath>
          <SharedName>Kept.Pkg</SharedName>
          <SharedName Condition=" false ">Ignored.Pkg</SharedName>
        </PropertyGroup>
        <PropertyGroup Condition="FALSE">
          <DirectoryBuildTargetsPath Condition="'$(Flag)' == '1'" />
          <ManagePackageVersionsCentrally>false</ManagePackageVersionsCentrally>
        </PropertyGroup>
        <ImportGroup Condition=" false ">
          <Import Project="MissingGrouped.props" />
        </ImportGroup>
        <Import Project="MissingInline.props" Condition="FALSE" />
        <Import Project="shared-deps.props" />
        <Choose>
          <When Condition=" false ">
            <ItemGroup>
              <PackageReference Include="FromDisabledWhen" />
            </ItemGroup>
          </When>
        </Choose>
        <ItemGroup Condition="false">
          <Compile Remove="Kept.cs" />
          <Compile Include="Skipped.cs" />
          <PackageReference Include="$(DynamicIgnored)" />
          <ProjectReference Include="../Ignored/Ignored.csproj" />
        </ItemGroup>
        <ItemGroup>
          <PackageReference Include="$(SharedName)" />
          <Compile Include="Skipped.cs" Condition=" false " />
        </ItemGroup>
      </Project>"#;
    let facts = parse_with_sources(
        &fixture.join("App.csproj"),
        xml,
        &all_files,
        &inventory_set,
        Some(&store),
    );
    assert_eq!(
        facts.directory_build_targets_path,
        P::Explicit(custom_targets)
    );
    assert!(facts.skipped_imports.is_empty());
    assert!(facts.compile_files.contains(&kept));
    assert!(facts.package_references.contains("Kept.Pkg"));
    assert!(facts.package_references.contains("From.SharedProps"));
    assert!(!facts.package_references.contains("FromDisabledWhen"));
    assert!(facts.unresolved_package_references.is_empty());
    assert_eq!(
        facts.project_references,
        BTreeSet::from([fixture.join("Core/Core.csproj")])
    );

    // Non-literal conditions (including compound expressions containing `false`)
    // remain uncertain rather than being treated as false.
    let uncertain_xml = r#"<Project Sdk="Microsoft.NET.Sdk">
        <PropertyGroup>
          <DirectoryBuildTargetsPath>Custom.targets</DirectoryBuildTargetsPath>
          <DirectoryBuildTargetsPath Condition="false and '$(Flag)' == '1'" />
        </PropertyGroup>
        <Import Project="Missing.props" Condition="'$(Configuration)' == 'Release'" />
      </Project>"#;
    let uncertain = parse_project_static(&fixture.join("App.csproj"), uncertain_xml, &all_files);
    assert_eq!(
        uncertain.directory_build_targets_path,
        P::Unresolved("<empty>".into())
    );
    assert!(uncertain
        .skipped_imports
        .iter()
        .any(|m| m.contains("Missing.props")));
}
