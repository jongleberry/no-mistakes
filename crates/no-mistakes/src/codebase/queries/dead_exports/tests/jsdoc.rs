// no-mistakes-disable-file test-correspondence: child module of dead_exports/tests.rs
use super::*;

#[test]
fn jsdoc_imports_fixture_and_gaps() {
    let fixture = compute(&DeadExportsArgs {
        file: PathBuf::from("ledger.ts"),
        names: Vec::new(),
        root: Some(named_fixture("jsdoc-imports")),
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap();
    assert!(!fixture.diagnostics.is_partial());
    let credit = fixture.results.iter().find(|r| r.name == "Credit").unwrap();
    let dormant = fixture
        .results
        .iter()
        .find(|r| r.name == "Dormant")
        .unwrap();
    assert!(credit.referenced);
    assert_eq!(credit.importer_count, 2);
    assert!(!dormant.referenced);
    assert_eq!(dormant.importer_count, 0);

    let gaps_root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/jsdoc-imports/gaps"),
    );
    let gaps = compute(&DeadExportsArgs {
        file: PathBuf::from("types.ts"),
        names: Vec::new(),
        root: Some(gaps_root),
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap();
    assert!(gaps.diagnostics.is_partial());
    let value = serde_json::to_value(&gaps.diagnostics).unwrap();
    let mut incomplete: Vec<_> = value["incompleteFiles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            (
                entry["file"].as_str().unwrap().replace('\\', "/"),
                entry["reason"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    incomplete.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        incomplete,
        vec![
            ("missing.js".to_string(), "jsdoc-import".to_string()),
            ("unsupported.jsx".to_string(), "jsdoc-import".to_string()),
        ]
    );
}
