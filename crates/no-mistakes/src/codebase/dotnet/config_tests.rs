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
    assert!(
        parse_solution_projects_for_path(&root, &root.join("bad.slnx"), "<Solution><broken")
            .is_empty()
    );
}
