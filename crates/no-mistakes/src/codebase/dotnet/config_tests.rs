use super::*;
use std::collections::BTreeSet;
use std::path::PathBuf;

#[test]
fn configured_projects_parses_slnx_xml_solutions() {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/dotnet-graph-gaps/fixture"),
    );
    let config = crate::config::v2::load_v2_config(&root, None).unwrap();
    let projects = configured_projects(&root, &config.tests.dotnet);
    let paths: BTreeSet<_> = projects.iter().map(|p| p.project.as_str()).collect();
    assert_eq!(
        paths,
        BTreeSet::from([
            "src/Core/Core.csproj",
            "src/App/App.csproj",
            "src/NoProps/NoProps.csproj",
            "tests/App.Tests/App.Tests.csproj",
            "tests/HelperLib/HelperLib.csproj",
        ])
    );
    assert!(is_solution_path("Workspace.slnx"));
    assert!(is_solution_path("Legacy.SLN"));
    assert!(!is_solution_path("Workspace.csproj"));
    let err = parse_solution_projects_for_path(&root, &root.join("bad.slnx"), "<Solution><broken")
        .unwrap_err();
    assert!(err.starts_with(MALFORMED_SLNX_PREFIX), "{err}");
    assert_eq!(
        parse_solution_projects_for_path(&root, &root.join("empty.slnx"), "<Solution />").unwrap(),
        Vec::new()
    );
}

#[test]
fn configured_projects_with_diagnostics_distinguishes_malformed_and_empty_slnx() {
    let malformed_root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/forbidden-dependencies/fixture/dotnet-slnx-malformed"),
    );
    let malformed_config = crate::config::v2::load_v2_config(&malformed_root, None).unwrap();
    let malformed =
        configured_projects_with_diagnostics(&malformed_root, &malformed_config.tests.dotnet);
    assert!(malformed.projects.is_empty());
    assert_eq!(malformed.solution_errors.len(), 1);
    assert!(malformed.solution_errors[0]
        .path
        .ends_with("Workspace.slnx"));
    assert!(malformed.solution_errors[0]
        .message
        .starts_with(MALFORMED_SLNX_PREFIX));

    let empty_root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/forbidden-dependencies/fixture/dotnet-slnx-empty"),
    );
    let empty_config = crate::config::v2::load_v2_config(&empty_root, None).unwrap();
    let empty = configured_projects_with_diagnostics(&empty_root, &empty_config.tests.dotnet);
    assert!(empty.projects.is_empty());
    assert!(empty.solution_errors.is_empty());
}
