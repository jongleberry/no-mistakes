use crate::analysis::coverage::build_coverage as build_coverage_report;
use crate::analysis::types::{
    CoverageInputs, FetchIndex, SelectorHelperReference, SelectorHelperReferenceWithValue,
    UniqueSelectorPolicy,
};
use crate::selectors::{self, AppSelectorValue};
use std::path::{Path, PathBuf};

#[test]
fn helper_reference_hints_are_scoped_to_test_id_attributes() {
    let root = Path::new("/repo");
    let app_selectors = vec![
        selectors::AppSelector {
            file: PathBuf::from("/repo/web/app/page.tsx"),
            attribute: "data-testid".to_string(),
            value: AppSelectorValue::Exact("save".to_string()),
            line: 1,
            recovered: false,
            origin: None,
            certainty: Default::default(),
        },
        selectors::AppSelector {
            file: PathBuf::from("/repo/web/app/page.tsx"),
            attribute: "id".to_string(),
            value: AppSelectorValue::Exact("save".to_string()),
            line: 1,
            recovered: false,
            origin: None,
            certainty: Default::default(),
        },
    ];
    let helper_references = vec![SelectorHelperReferenceWithValue {
        attribute: "data-testid".to_string(),
        value: "save".to_string(),
        reference: SelectorHelperReference {
            test_file: std::sync::Arc::new("tests/e2e/app.spec.ts".to_string()),
            line: 4,
            call: "getSaveLocator(...)".to_string(),
        },
    }];

    let report = build_coverage_report(CoverageInputs {
        possible_edges: &[],
        root,
        routes: &[],
        app_selectors: &app_selectors,
        app_selector_occurrences: &app_selectors,
        edges: &[],
        helper_references: &helper_references,
        ignore_routes: &[],
        unique_selector_policy: UniqueSelectorPolicy::default(),
        fetch_index: &FetchIndex::new(),
    });

    let test_id_selector = report
        .selectors
        .iter()
        .find(|selector| selector.attribute == "data-testid")
        .expect("data-testid selector");
    let id_selector = report
        .selectors
        .iter()
        .find(|selector| selector.attribute == "id")
        .expect("id selector");

    assert_eq!(test_id_selector.helper_references.len(), 1);
    assert!(id_selector.helper_references.is_empty());
}
