use super::*;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/react-traits-usages/basic/fixture")
}

/// Resolver inputs for a request that prepared no files.
fn empty_resolution() -> crate::codebase::import_lookup::ImportInputs<'static> {
    static EMPTY: std::sync::LazyLock<(
        crate::codebase::ts_resolver::TsConfigCatalog,
        crate::codebase::workspace_resolution::IndexedWorkspaceMap,
        std::sync::Arc<AnalysisSession>,
        crate::codebase::dependencies::graph::GraphFiles,
    )> = std::sync::LazyLock::new(|| {
        (
            crate::codebase::ts_resolver::TsConfigCatalog::from_visible(&fixture(), &[], &[]),
            Default::default(),
            AnalysisSession::disabled(),
            crate::codebase::dependencies::graph::GraphFiles::from_files(Vec::new()),
        )
    });
    crate::codebase::import_lookup::ImportInputs {
        catalog: &EMPTY.0,
        files: &EMPTY.3,
        workspace: &EMPTY.1,
        session: &EMPTY.2,
    }
}

#[test]
fn usages_with_symbol_reports_callsites_stories_tests_and_prop_types() {
    let root = fixture();
    let report = run_usages(
        &root,
        None,
        "app/components/button.tsx#Button",
        &[],
        &UsagesInclude::all(),
    )
    .unwrap();

    assert_eq!(report.target.file, "app/components/button.tsx");
    assert_eq!(report.target.symbol.as_deref(), Some("Button"));
    assert_eq!(report.callsites.len(), 5);
    // Sorted by (file, line).
    let files: Vec<&str> = report.callsites.iter().map(|c| c.file.as_str()).collect();
    let mut sorted = files.clone();
    sorted.sort_unstable();
    assert_eq!(files, sorted);

    let home = report
        .callsites
        .iter()
        .find(|c| c.file == "app/pages/home.tsx")
        .unwrap();
    assert_eq!(home.component, "Button");
    assert_eq!(
        home.props,
        vec!["variant".to_string(), "onClick".to_string()]
    );
    assert!(!home.has_spread);

    let dashboard = report
        .callsites
        .iter()
        .find(|c| c.file == "app/pages/dashboard.tsx")
        .unwrap();
    assert!(dashboard.has_spread);
    assert!(dashboard.props.is_empty());

    assert_eq!(
        report.stories.unwrap(),
        vec!["app/components/button.stories.tsx".to_string()]
    );
    assert_eq!(
        report.tests.unwrap(),
        vec!["app/components/button.test.tsx".to_string()]
    );
    assert_eq!(
        report.prop_types.unwrap(),
        vec!["ButtonProps".to_string(), "ButtonVariant".to_string()]
    );
}

#[test]
fn usages_without_symbol_matches_all_exports_in_file() {
    let root = fixture();
    let report = run_usages(
        &root,
        None,
        "app/components/button.tsx",
        &[],
        &UsagesInclude::all(),
    )
    .unwrap();
    assert!(report.target.symbol.is_none());
    assert_eq!(report.callsites.len(), 5);
}

#[test]
fn include_props_only_omits_stories_and_tests() {
    let root = fixture();
    let include = UsagesInclude::parse(Some("props")).unwrap();
    let report = run_usages(
        &root,
        None,
        "app/components/button.tsx#Button",
        &[],
        &include,
    )
    .unwrap();
    assert!(report.stories.is_none());
    assert!(report.tests.is_none());
    assert!(report.prop_types.is_some());
    assert_eq!(report.callsites.len(), 5);
}

#[test]
fn unknown_symbol_yields_no_callsites_but_keeps_prop_types() {
    let root = fixture();
    let report = run_usages(
        &root,
        None,
        "app/components/button.tsx#DoesNotExist",
        &[],
        &UsagesInclude::all(),
    )
    .unwrap();
    assert!(report.callsites.is_empty());
    assert!(report.stories.unwrap().is_empty());
    assert!(report.tests.unwrap().is_empty());
    assert!(!report.prop_types.unwrap().is_empty());
}

#[test]
fn scan_targets_narrow_the_search() {
    let root = fixture();
    let report = run_usages(
        &root,
        None,
        "app/components/button.tsx#Button",
        &["app/pages/**/*.tsx".to_string()],
        &UsagesInclude::all(),
    )
    .unwrap();
    assert_eq!(report.callsites.len(), 3);
    assert!(report.stories.unwrap().is_empty());
}

#[test]
fn absolute_target_path_is_accepted() {
    let root = fixture();
    let absolute = root.join("app/components/button.tsx");
    let target = format!("{}#Button", absolute.to_str().unwrap());
    let report = run_usages(&root, None, &target, &[], &UsagesInclude::all()).unwrap();
    assert_eq!(report.callsites.len(), 5);
}

#[test]
fn target_file_not_found_is_an_error() {
    let root = fixture();
    let err = run_usages(
        &root,
        None,
        "app/components/missing.tsx",
        &[],
        &UsagesInclude::all(),
    )
    .unwrap_err();
    assert!(err.to_string().contains("target file not found"));

    let escaped =
        run_usages(&root, None, "../outside.tsx", &[], &UsagesInclude::all()).unwrap_err();
    assert!(escaped.to_string().contains("target file not found"));

    let outside_abs = run_usages(
        &root,
        None,
        "/nonexistent-outside-root/button.tsx",
        &[],
        &UsagesInclude::all(),
    )
    .unwrap_err();
    assert!(outside_abs.to_string().contains("target file not found"));
}

#[test]
fn backslash_relative_target_resolves_identically() {
    let root = fixture();
    let report = run_usages(
        &root,
        None,
        "app\\components\\button.tsx#Button",
        &[],
        &UsagesInclude::all(),
    )
    .unwrap();
    assert_eq!(report.target.file, "app/components/button.tsx");
    assert_eq!(report.callsites.len(), 5);
}

#[cfg(unix)]
#[test]
fn symlinked_parent_target_resolves_through_filesystem() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/react-traits-usages/symlink-target/fixture");
    let report = run_usages(
        &root,
        None,
        "app/link/../Button.tsx#Button",
        &[],
        &UsagesInclude::all(),
    )
    .unwrap();

    assert_eq!(report.callsites.len(), 1);
    assert_eq!(report.callsites[0].file, "app/pages/home.tsx");
    assert_eq!(report.prop_types.unwrap(), vec!["CorrectProps".to_string()]);
}

#[test]
fn parent_relative_target_and_frontend_root_resolve() {
    let fixture_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/react-traits-usages/parent-relative/fixture");
    let app_root = fixture_root.join("app");
    let direct = run_usages(
        &app_root,
        None,
        "../shared/Button.tsx#Button",
        &[],
        &UsagesInclude::all(),
    )
    .unwrap();
    assert_eq!(direct.target.symbol.as_deref(), Some("Button"));
    assert_eq!(direct.prop_types.unwrap(), vec!["ButtonProps".to_string()]);

    let parent_visible_paths = crate::codebase::ts_source::discover_visible_paths(&fixture_root);
    let via_frontend_root = run_usages_from_visible(
        &app_root,
        "../shared/Button.tsx#Button",
        &["Page.tsx".to_string()],
        &UsagesInclude::all(),
        &crate::react_traits::report::types::FileConfig {
            frontend_root: Some("../web".to_string()),
            assert_no_fetch: None,
        },
        &parent_visible_paths,
        None,
        &AnalysisSession::disabled(),
        None,
    )
    .unwrap();
    assert_eq!(via_frontend_root.callsites.len(), 1);
    assert_eq!(via_frontend_root.callsites[0].component, "Button");
}

#[test]
fn loaded_usages_rejects_an_absolute_missing_target() {
    let root = fixture();
    let config = crate::config::v2::load_v2_config(&root, None).unwrap();
    let missing = root.join("app/components/missing.tsx");
    let error = run_usages_with_loaded_config_and_facts(
        &root,
        &config,
        &missing.to_string_lossy(),
        &[],
        &UsagesInclude::all(),
        &crate::codebase::check_facts::CheckFactMap::default(),
        &empty_resolution(),
    )
    .unwrap_err();
    assert!(error.to_string().contains("target file not found"));
}

#[test]
fn loaded_usages_skips_files_without_prepared_usage_facts() {
    let root = fixture();
    let target = root.join("app/components/button.tsx");
    let config = crate::config::v2::load_v2_config(&root, None).unwrap();
    let facts = crate::codebase::check_facts::CheckFactMap {
        files: vec![target.clone()],
        ..Default::default()
    };
    let report = run_usages_with_loaded_config_and_facts(
        &root,
        &config,
        "app/components/button.tsx#Button",
        &[],
        &UsagesInclude::all(),
        &facts,
        &empty_resolution(),
    )
    .unwrap();
    assert!(report.callsites.is_empty());
    assert!(report.stories.unwrap().is_empty());
    assert!(report.tests.unwrap().is_empty());
}

#[test]
fn run_usages_returns_error_for_nonexistent_config_path() {
    let root = fixture();
    let error = run_usages(
        &root,
        Some(Path::new("missing-no-mistakes.yaml")),
        "app/components/button.tsx#Button",
        &[],
        &UsagesInclude::all(),
    )
    .unwrap_err();
    assert!(error.to_string().contains("missing-no-mistakes.yaml"));
}

#[test]
fn collect_usage_file_facts_keeps_import_specifiers_unresolved() {
    let file = fixture().join("app/pages/home.tsx");
    let source = std::fs::read_to_string(&file).unwrap();
    let facts = crate::ast::with_program(&file, &source, |program, _| {
        collect_usage_file_facts(&file, &source, program)
    })
    .unwrap();
    assert!(!facts.imports.is_empty());
    assert!(!facts.callsites.is_empty());
}

#[test]
fn missing_target_file_has_no_prop_types() {
    let missing = fixture().join("app/components/not-on-disk.tsx");
    assert!(super::helpers::prop_type_names_with_sources(&missing, None).is_none());
}

#[test]
fn a_scanned_file_that_does_not_parse_is_named_and_the_rest_is_reported() {
    let root = fixture().join("../../broken-scanned/fixture");
    let report = run_usages(
        &root,
        None,
        "src/Button.tsx#Button",
        &[],
        &UsagesInclude::all(),
    )
    .unwrap();
    assert_eq!(report.callsites.len(), 1);
    assert_eq!(report.callsites[0].file, "src/Page.tsx");
    assert_eq!(report.incomplete_files.len(), 1);
    assert_eq!(report.incomplete_files[0].file, "src/Broken.tsx");
    assert_eq!(report.incomplete_files[0].reason, "parse-error");
}

#[test]
fn a_scanned_file_that_cannot_be_read_is_named() {
    let file = fixture().join("app/pages/not-on-disk.js");
    let reads = super::read::Reads::default();
    let read = super::read::read_file(&file, None, &AnalysisSession::disabled());
    reads.insert(file, read);
    let files = super::read::incomplete_files(&fixture(), &reads);
    assert_eq!(files[0].file, "app/pages/not-on-disk.js");
    assert_eq!(files[0].reason, "operational-error");
}

#[test]
fn include_parse_handles_subsets_and_rejects_unknown() {
    let all = UsagesInclude::parse(None).unwrap();
    assert!(all.stories && all.tests && all.prop_types);
    let subset = UsagesInclude::parse(Some("stories, tests")).unwrap();
    assert!(subset.stories && subset.tests && !subset.prop_types);
    let empty = UsagesInclude::parse(Some("")).unwrap();
    assert!(!empty.stories && !empty.tests && !empty.prop_types);
    assert!(UsagesInclude::parse(Some("bogus")).is_err());
}

#[test]
fn split_target_parses_symbol_suffix() {
    assert_eq!(
        split_target("a/b.tsx#Btn"),
        ("a/b.tsx", Some("Btn".to_string()))
    );
    assert_eq!(split_target("a/b.tsx#"), ("a/b.tsx", None));
    assert_eq!(split_target("a/b.tsx"), ("a/b.tsx", None));
}

#[test]
fn classifies_story_and_test_files() {
    // Nested and bare paths exercise both basename branches.
    assert!(is_story("app/components/x.stories.tsx"));
    assert!(is_story("x.stories.tsx"));
    assert!(!is_story("app/x.tsx"));
    assert!(is_test("a/b/c.test.ts"));
    assert!(is_test("a.spec.tsx"));
    assert!(!is_test("a.tsx"));
}

#[test]
fn split_workspace_react_usages_follow_main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/workspace-main-field/fixture/split")
        .canonicalize()
        .unwrap();
    let report = run_usages(
        &root,
        None,
        "packages/ui/index.js#Button",
        &[],
        &UsagesInclude::all(),
    )
    .unwrap();
    assert_eq!(report.callsites.len(), 1);
    assert_eq!(report.callsites[0].file, "app.tsx");
}

#[test]
fn dynamic_named_exports_keep_jsx_props_and_spreads() {
    let root = fixture()
        .join("../../dynamic/fixture")
        .canonicalize()
        .unwrap();
    let report = run_usages(&root, None, "panel.tsx#Panel", &[], &UsagesInclude::all()).unwrap();
    let sites = report.callsites;
    assert_eq!(sites.len(), 2);
    assert_eq!(sites[0].component, "Panel");
    assert_eq!(sites[0].file, "screen.tsx");
    assert_eq!(sites[0].line, 11);
    assert_eq!(sites[0].props, ["compact"]);
    assert!(!sites[0].has_spread);
    assert_eq!(sites[1].line, 12);
    assert!(sites[1].has_spread);

    for target in ["screen.tsx#Second", "screen.tsx"] {
        let wrapper = run_usages(&root, None, target, &[], &UsagesInclude::all()).unwrap();
        assert_eq!(wrapper.callsites.len(), 1, "{target}");
        let site = &wrapper.callsites[0];
        assert_eq!(site.component, "Second");
        assert_eq!(site.line, 12);
        assert!(site.has_spread);
    }
}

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
