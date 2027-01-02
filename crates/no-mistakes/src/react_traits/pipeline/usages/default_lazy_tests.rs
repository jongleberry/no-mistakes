use super::tests::{empty_resolution, fixture};
use super::*;

#[test]
fn default_lazy_wrappers_and_then_rejection_handlers() {
    use crate::codebase::check_facts::{collect_check_facts, CheckFactPlan};
    let root = fixture()
        .join("../../default-lazy/fixture")
        .canonicalize()
        .unwrap();
    let query = |target, scan: &[String]| {
        run_usages(&root, None, target, scan, &UsagesInclude::all()).unwrap()
    };
    let lines = |report: &UsagesReport| report.callsites.iter().map(|s| s.line).collect::<Vec<_>>();

    let default_target = query("lamp.tsx#default", &[]);
    assert_eq!(lines(&default_target), [17, 19]);
    assert_eq!(default_target.incomplete_files.len(), 1);
    assert_eq!(
        default_target.incomplete_files[0].file,
        "default_uncertain.tsx"
    );
    assert_eq!(default_target.incomplete_files[0].reason, "missing-facts");
    assert!(default_target.incomplete_files[0]
        .message
        .contains("default"));

    let shade = query("lamp.tsx#Shade", &[]);
    assert_eq!(lines(&shade), [18, 20, 21]);
    assert_eq!(shade.incomplete_files.len(), 1);
    assert_eq!(shade.incomplete_files[0].file, "default_uncertain.tsx");

    let fallback = query("fallback.tsx#Fallback", &[]);
    assert!(fallback.callsites.is_empty());
    assert_eq!(fallback.incomplete_files.len(), 1);
    assert_eq!(fallback.incomplete_files[0].file, "view.tsx");
    assert_eq!(fallback.incomplete_files[0].reason, "missing-facts");
    assert!(fallback.incomplete_files[0]
        .message
        .contains("fallback component WithThenFallback"));

    let other = query("other.tsx", &[]);
    assert!(other.callsites.is_empty());
    assert_eq!(other.incomplete_files.len(), 1);
    assert_eq!(other.incomplete_files[0].file, "default_uncertain.tsx");

    let opaque = query("default_opaque.tsx#default", &[]);
    assert_eq!(opaque.incomplete_files.len(), 1);
    assert_eq!(opaque.incomplete_files[0].file, "default_opaque.tsx");
    assert!(opaque.incomplete_files[0].message.contains("default"));

    // Narrow scan and prepared analysis match for default-exported lazy components.
    let scan = ["view.tsx".to_string()];
    assert_eq!(
        lines(&query("lamp.tsx#default", &scan)),
        lines(&default_target)
    );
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
    let include = UsagesInclude::parse(Some("tests")).unwrap();
    let expected = query("lamp.tsx#default", &[]);
    let prepared = run_usages_with_loaded_config_and_facts(
        &root,
        &config,
        "lamp.tsx#default",
        &[],
        &include,
        &shared,
        &resolution,
    )
    .unwrap();
    assert_eq!(
        serde_json::to_value(prepared).unwrap(),
        serde_json::to_value(UsagesReport {
            stories: None,
            prop_types: None,
            target: crate::react_traits::report::types::UsagesTarget {
                fetches: None,
                ..expected.target
            },
            ..expected
        })
        .unwrap()
    );
}

#[test]
fn usage_collection_builds_at_most_one_semantic_per_file() {
    let file = fixture().join("../../default-lazy/fixture/view.tsx");
    let source = std::fs::read_to_string(&file).unwrap();
    let metric = "react_usages.semantic_builds";
    crate::ast::with_program(&file, &source, |program, _| {
        let semantic = oxc_semantic::SemanticBuilder::new()
            .with_build_nodes(true)
            .build(program)
            .semantic;
        let prebuilt_observer = crate::diagnostics::InvocationObserver::new(true);
        let with_prebuilt =
            crate::diagnostics::with_observer(Some(prebuilt_observer.clone()), || {
                collect_usage_file_facts(&file, &source, program, Some(&semantic))
            });
        assert_eq!(
            prebuilt_observer
                .snapshot()
                .work
                .get(metric)
                .copied()
                .unwrap_or(0),
            0
        );

        let standalone_observer = crate::diagnostics::InvocationObserver::new(true);
        let without_prebuilt =
            crate::diagnostics::with_observer(Some(standalone_observer.clone()), || {
                collect_usage_file_facts(&file, &source, program, None)
            });
        assert_eq!(
            standalone_observer
                .snapshot()
                .work
                .get(metric)
                .copied()
                .unwrap_or(0),
            1
        );
        let mut prebuilt_imports = with_prebuilt.imports;
        let mut standalone_imports = without_prebuilt.imports;
        prebuilt_imports.sort();
        standalone_imports.sort();
        assert_eq!(prebuilt_imports, standalone_imports);
        assert_eq!(
            with_prebuilt.callsites.len(),
            without_prebuilt.callsites.len()
        );
    })
    .unwrap();
}
