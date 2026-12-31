// no-mistakes-disable-file test-correspondence: child module of dead_exports/tests.rs
use super::*;

#[test]
fn tanstack_router_generated_tree_marks_exports_generated() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/retained-exports/tanstack-generated-tree"),
    );
    let report = compute(&DeadExportsArgs {
        file: PathBuf::from("src/routeTree.gen.ts"),
        names: Vec::new(),
        root: Some(root),
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap();
    assert!(report.generated);
    assert!(report.any_dead);
    assert_eq!(report.exit_code(), ExitCode::FAILURE);

    let full_path = report
        .results
        .iter()
        .find(|row| row.name == "FileRoutesByFullPath")
        .unwrap();
    assert!(!full_path.referenced);
    assert!(full_path.generated);

    let tree = report
        .results
        .iter()
        .find(|row| row.name == "routeTree")
        .unwrap();
    assert!(tree.referenced);
    assert!(tree.generated);

    let mut out = Vec::new();
    render(&report, Format::Human, &mut out).unwrap();
    let human = String::from_utf8(out).unwrap();
    assert!(
        human.contains("FileRoutesByFullPath: DEAD (generated; edit generator inputs and regenerate instead of editing this file)"),
        "{human}"
    );
    assert!(
        human.contains("routeTree: referenced (1) [generated]"),
        "{human}"
    );
}
