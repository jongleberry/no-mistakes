use super::tests::{empty_resolution, fixture};
use super::*;

#[test]
fn lazy_wrappers_follow_lexical_bindings_and_distinct_exports() {
    let root = fixture().join("../../lazy/fixture").canonicalize().unwrap();
    let query = |target, scan: &[String]| {
        run_usages(&root, None, target, scan, &UsagesInclude::all()).unwrap()
    };
    let lines = |report: &UsagesReport| report.callsites.iter().map(|s| s.line).collect::<Vec<_>>();
    let named = query("lamp.tsx#Lamp", &[]);
    assert_eq!(lines(&named), [26, 27, 28, 29, 30, 33, 36, 37, 38]);
    assert_eq!(lines(&query("lamp.tsx#default", &[])), [11, 11, 31, 32, 34]);
    assert_eq!(lines(&query("lamp.tsx#Shade", &[])), [2, 35]);
    assert_eq!(lines(&query("wrapper.tsx#Wrapped", &[])), [37, 38]);
    assert_eq!(lines(&query("barrel.ts#Relay", &[])), [38]);
    assert_eq!(
        lines(&query("lamp.tsx#Lamp", &["view.tsx".into()])),
        lines(&named)
    );
    assert_eq!(named.incomplete_files.len(), 3);
    for name in ["Mutable", "Choice", "Unknown"] {
        assert!(named.incomplete_files.iter().any(|gap| {
            gap.file == "view.tsx" && gap.reason == "missing-facts" && gap.message.contains(name)
        }));
    }
}

#[test]
fn lazy_wrappers_prepared_report_matches_a_narrow_scan() {
    use crate::codebase::check_facts::{collect_check_facts, CheckFactPlan};
    let root = fixture().join("../../lazy/fixture").canonicalize().unwrap();
    let config = crate::config::v2::load_v2_config(&root, None).unwrap();
    let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::new(&root);
    let visible = snapshot.paths_for(&root);
    let plan = CheckFactPlan {
        symbols: true,
        react_usages: true,
        ..Default::default()
    };
    let shared = collect_check_facts(&root, visible.to_vec(), plan);
    let files = crate::codebase::import_lookup::file_list(&visible);
    let resolution = crate::codebase::import_lookup::ImportInputs {
        files: &files,
        ..empty_resolution()
    };
    let scan = ["view.tsx".to_string()];
    let target = "lamp.tsx#Lamp";
    let include = UsagesInclude::parse(Some("tests")).unwrap();
    let expected = run_usages(&root, None, target, &scan, &include).unwrap();
    let prepared = run_usages_with_loaded_config_and_facts(
        &root,
        &config,
        target,
        &scan,
        &include,
        &shared,
        &resolution,
    )
    .unwrap();
    assert_eq!(
        serde_json::to_value(prepared).unwrap(),
        serde_json::to_value(expected).unwrap()
    );
}

#[test]
fn lazy_wrappers_report_ambiguous_options_and_unrelated_selections() {
    let root = fixture()
        .join("../../uncertain/fixture")
        .canonicalize()
        .unwrap();
    let report = run_usages(&root, None, "lamp.tsx", &[], &UsagesInclude::all()).unwrap();
    assert!(report.callsites.is_empty());
    assert_eq!(report.incomplete_files.len(), 9);
    assert!(report
        .incomplete_files
        .iter()
        .all(|gap| gap.reason == "missing-facts"));
}
