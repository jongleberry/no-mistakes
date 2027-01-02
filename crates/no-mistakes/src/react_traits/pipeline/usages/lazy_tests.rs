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
    assert_eq!(named.incomplete_files.len(), 2);
    for name in ["Mutable", "Choice"] {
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
    // The import before catch is proven even when the fallback is opaque.
    assert_eq!(report.callsites.len(), 1);
    assert_eq!(report.callsites[0].line, 14);
    assert_eq!(report.incomplete_files.len(), 6);
    assert!(report
        .incomplete_files
        .iter()
        .all(|gap| gap.reason == "missing-facts"));
}

fn selection(target: &str, scan: &str) -> UsagesReport {
    let root = fixture()
        .join("../../selection/fixture")
        .canonicalize()
        .unwrap();
    run_usages(&root, None, target, &[scan.into()], &UsagesInclude::all()).unwrap()
}

#[test]
fn lazy_wrappers_named_loaders_preloading_async_objects_and_recovery() {
    let query = |target| selection(target, "resolved.tsx");
    let named = query("lamp.tsx#Lamp");
    let lines: Vec<_> = named.callsites.iter().map(|site| site.line).collect();
    assert_eq!(lines, [18, 19, 21, 22, 23]);
    assert!(named.incomplete_files.is_empty());
    assert_eq!(query("lamp.tsx#default").callsites[0].line, 20);
    let panel = query("resolved.tsx#Panel");
    assert_eq!(panel.callsites[0].line, 24);
    assert!(panel.incomplete_files.is_empty());
    let fallback = query("fallback.tsx#Fallback");
    assert!(fallback.callsites.is_empty());
    assert_eq!(fallback.incomplete_files.len(), 1);
    assert!(fallback.incomplete_files[0]
        .message
        .contains("fallback component F"));
}

#[test]
fn lazy_wrappers_warn_only_for_reachable_choices_and_bindings() {
    let gaps = |target: &str| {
        let report = selection(target, "choices.tsx");
        assert_eq!(
            report.callsites.len(),
            usize::from(target == "choices.tsx#Opaque")
        );
        report
            .incomplete_files
            .into_iter()
            .map(|gap| gap.message)
            .collect::<Vec<_>>()
    };
    for target in ["other.tsx", "third.tsx"] {
        let warnings = gaps(target);
        assert_eq!(warnings.len(), 3);
        for name in ["Choice", "Changed", "Mixed"] {
            assert!(warnings.iter().any(|w| w.contains(name)));
        }
    }
    for target in ["lamp.tsx#Lamp", "barrel.ts#Bulb"] {
        let warnings = gaps(target);
        assert_eq!(warnings.len(), 2);
        assert!(warnings.iter().any(|w| w.contains("Pick")));
    }
    let unrelated = gaps("fallback.tsx");
    assert_eq!(unrelated.len(), 1);
    assert!(unrelated[0].contains("Mixed"));
    for name in ["Hidden", "Opaque"] {
        let mut warnings = gaps(&format!("choices.tsx#{name}"));
        // Hidden is local to Shadow. Its missing export is independent of
        // the two loader warnings that also apply to the exported Opaque.
        if name == "Hidden" {
            let index = warnings
                .iter()
                .position(|message| {
                    message.starts_with("Cannot resolve the declaring file for Hidden.")
                })
                .unwrap_or_else(|| panic!("missing export diagnostic: {warnings:?}"));
            warnings.remove(index);
        }
        assert_eq!(warnings.len(), 2, "{name}: {warnings:?}");
        assert!(warnings.iter().any(|w| w.contains(name)));
    }
    assert_eq!(
        selection("resolved.tsx", "imported.tsx")
            .incomplete_files
            .len(),
        1
    );
    assert!(selection("other.tsx", "imported.tsx")
        .incomplete_files
        .is_empty());
}
