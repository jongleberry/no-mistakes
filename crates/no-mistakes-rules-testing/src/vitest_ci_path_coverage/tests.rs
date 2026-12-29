use super::*;
use crate::test_support::test_case_path;

#[test]
fn coverage_paths_include_real_files_and_recursive_witnesses_once() {
    let root = test_case_path("rules/vitest-ci-path-coverage/glob-witness");
    let unit = CoverageUnit {
        project: "backend".to_string(),
        source: CoverageSource::ConfiguredSource,
        patterns: vec!["src/**/*.ts".to_string(), "!src/generated/**".to_string()],
    };
    let files = vec![root.join("src/index.ts"), root.join("src/index.ts")];

    let (paths, _) = coverage_paths::coverage_paths(&root, &unit, &files).unwrap();

    assert_eq!(
        paths
            .iter()
            .map(|path| path.rel.as_str())
            .collect::<Vec<_>>(),
        vec![
            "src/index.ts",
            "src/__no_mistakes_witness__/nested/__no_mistakes_witness__.ts"
        ]
    );
    assert!(!paths[0].synthetic);
    assert!(paths[1].synthetic);
}

#[test]
fn coverage_paths_reports_invalid_glob_context() {
    let root = test_case_path("rules/vitest-ci-path-coverage/glob-witness");
    let unit = CoverageUnit {
        project: "backend".to_string(),
        source: CoverageSource::ConfiguredSource,
        patterns: vec!["[".to_string()],
    };
    let error = coverage_paths::coverage_paths(&root, &unit, &[]).unwrap_err();

    assert!(error
        .to_string()
        .contains("invalid glob in vitest-ci-path-coverage backend"));
}

#[test]
fn witness_paths_skip_negated_and_broad_patterns() {
    assert!(
        coverage_paths::witness_paths(&["**".to_string(), "!src/**/*.ts".to_string()]).is_empty()
    );
    assert_eq!(
        coverage_paths::witness_paths(&["src/**.ts".to_string()]),
        vec!["src/__no_mistakes_witness__/nested.ts"]
    );
}

#[test]
fn witness_path_handles_supported_glob_tokens() {
    assert_eq!(
        coverage_paths::witness_path("src/**/{app,lib}/file[ab]?.\\*"),
        "src/__no_mistakes_witness__/nested/app/fileax.*"
    );
    assert_eq!(
        coverage_paths::witness_path("src/**/{app}/file.ts"),
        "src/__no_mistakes_witness__/nested/app/file.ts"
    );
    assert_eq!(coverage_paths::witness_path("[ab].ts"), "a.ts");
}

#[test]
fn double_star_suffix_globs_match_repo_root_files() {
    let compiled = globs::compile_patterns(&["**.ts".to_string()]).unwrap();

    assert!(globs::selected_by(&compiled, "index.ts"));
    assert!(globs::selected_by(&compiled, "src/index.ts"));

    let nested = globs::compile_patterns(&["src/**.test.ts/fixtures/**".to_string()]).unwrap();
    assert!(globs::selected_by(
        &nested,
        "src/foo.test.ts/fixtures/data.ts"
    ));
}

#[test]
fn double_star_inside_path_segments_compiles() {
    let compiled = globs::compile_patterns(&["src/foo**bar.ts".to_string()]).unwrap();

    assert_eq!(compiled.len(), 1);
}

#[test]
fn vitest_grouped_globs_select_ci_inputs_before_workflow_filtering() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/vitest-grouped");
    let files = [root.join("src/lantern.test.ts"), root.join("probe/a.ts")];
    let mut unit = CoverageUnit {
        project: "local".into(),
        source: CoverageSource::TestInclude,
        patterns: vec!["src/**/(*.)+(spec|test).+(ts|js)".into()],
    };
    let selected = |unit: &CoverageUnit| {
        coverage_paths::coverage_paths(&root, unit, &files)
            .unwrap()
            .0
            .into_iter()
            .filter(|path| !path.synthetic)
            .map(|path| path.rel)
            .collect::<Vec<_>>()
    };
    assert_eq!(selected(&unit), ["src/lantern.test.ts"]);
    unit.patterns.push("!src/@(lantern|torch).test.ts".into());
    assert!(selected(&unit).is_empty());
}

#[test]
fn vitest_grouped_globs_report_rejected_probe_as_uncertain() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/vitest-boundaries");
    let unit = CoverageUnit {
        project: "local".into(),
        source: CoverageSource::TestInclude,
        patterns: vec!["src/**/*.@(test|spec).ts".into(), "!**/*.test.ts".into()],
    };
    let result = evaluate_units(
        &root,
        &Options::default(),
        &[root.join("src/a/b.test.ts")],
        &[],
        &[],
        ("uncertain.config.ts", 1),
        &[unit],
    )
    .unwrap();
    assert!(result.findings.is_empty());
    assert_eq!(result.unanalyzable.len(), 1);
    assert_eq!(
        result.unanalyzable[0].target.as_deref(),
        Some("src/**/*.@(test|spec).ts")
    );
}
