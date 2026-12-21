use super::*;
use std::path::PathBuf;

fn fixture_root() -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/dotnet-graph-gaps/fixture"),
    )
}

#[test]
fn static_usings_cover_sdk_implicit_explicit_and_remove() {
    let root = fixture_root();
    let app_xml = std::fs::read_to_string(root.join("src/App/App.csproj")).unwrap();
    let app_usings = static_usings(&app_xml, &app_xml);
    assert!(app_usings.contains("Core.Beta"));
    assert!(app_usings.contains("System.Linq"));

    let web = r#"<Project Sdk="Microsoft.NET.Sdk.Web">
      <PropertyGroup><ImplicitUsings>true</ImplicitUsings></PropertyGroup>
      <ItemGroup>
        <Using Include="global::Custom.One;Custom.Two" />
        <Using Remove="System.Linq" />
        <Using Include="Ignored.Cond" Condition="'$(X)'=='1'" />
      </ItemGroup>
      <ItemGroup Condition="'$(Y)'=='1'">
        <Using Include="Ignored.Group" />
      </ItemGroup>
    </Project>"#;
    let web_usings = static_usings(web, web);
    assert!(web_usings.contains("Microsoft.AspNetCore.Http"));
    assert!(web_usings.contains("Custom.One"));
    assert!(web_usings.contains("Custom.Two"));
    assert!(!web_usings.contains("System.Linq"));
    assert!(!web_usings.contains("Ignored.Cond"));
    assert!(!web_usings.contains("Ignored.Group"));

    let worker = r#"<Project Sdk="Microsoft.NET.Sdk.Worker">
      <PropertyGroup><ImplicitUsings>enable</ImplicitUsings></PropertyGroup>
    </Project>"#;
    assert!(static_usings(worker, worker).contains("Microsoft.Extensions.Hosting"));
    assert!(static_usings("<broken", "").is_empty());
}

#[test]
fn test_project_and_directory_build_flags_handle_mtp_sdk_and_opt_outs() {
    let root = fixture_root();
    let no_props = std::fs::read_to_string(root.join("src/NoProps/NoProps.csproj")).unwrap();
    assert!(!directory_build_import_enabled(
        &no_props,
        "ImportDirectoryBuildProps"
    ));
    assert!(!directory_build_import_enabled(
        &no_props,
        "ImportDirectoryBuildTargets"
    ));
    let app = std::fs::read_to_string(root.join("src/App/App.csproj")).unwrap();
    assert!(directory_build_import_enabled(
        &app,
        "ImportDirectoryBuildProps"
    ));
    assert!(directory_build_import_enabled(
        &app,
        "ImportDirectoryBuildTargets"
    ));

    let mtp = std::fs::read_to_string(root.join("tests/App.Tests/App.Tests.csproj")).unwrap();
    assert!(is_test_project(
        &mtp,
        &BTreeSet::from(["Microsoft.Testing.Platform".to_string()])
    ));
    let helper = std::fs::read_to_string(root.join("tests/HelperLib/HelperLib.csproj")).unwrap();
    assert!(!is_test_project(
        &helper,
        &BTreeSet::from(["NUnit".to_string()])
    ));
    let mstest_sdk = r#"<Project Sdk="MSTest.Sdk/3.6.0"></Project>"#;
    assert!(is_test_project(mstest_sdk, &BTreeSet::new()));
    assert!(is_test_project(
        r#"<Project Sdk="Microsoft.NET.Sdk"></Project>"#,
        &BTreeSet::from(["Microsoft.Testing.Platform.MSBuild".to_string()])
    ));
}
