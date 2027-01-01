use no_mistakes_core::cli::Format;
use no_mistakes_core::codebase::queries::importers::{
    compute_with_config, ImportersArgs, ImportersReport,
};
use no_mistakes_core::codebase::queries::render::render;
use std::path::PathBuf;

fn ensure_hooks() {
    no_mistakes_core::tests::hooks::install(&no_mistakes_test_plan::CLI_HOOKS);
}

fn compute(args: &ImportersArgs) -> anyhow::Result<ImportersReport> {
    ensure_hooks();
    compute_with_config(args, None)
}

fn fixture_root() -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/queries/fixture"),
    )
}

fn test_plan_fixture_root(name: &str) -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan")
            .join(name),
    )
}

fn importers_fixture_root(name: &str) -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/importers")
            .join(name),
    )
}

fn args(file: &str, tests: bool) -> ImportersArgs {
    ImportersArgs {
        file: PathBuf::from(file),
        tests,
        root: Some(fixture_root()),
        tsconfig: None,
        format: None,
        json: false,
    }
}

#[test]
fn covering_imports_honor_paths_before_the_nested_base_url_with_tests() {
    for (target, reader, shadowed) in [
        (
            "reef/src/other/citrine.ts",
            "reef/src/reader.ts",
            &["reef/src/citrine.ts"][..],
        ),
        (
            "shoal/src/other/beryl.ts",
            "shoal/src/reader.ts",
            &["shoal/src/beryl.ts"][..],
        ),
        (
            "shoal/src/rare/jasper.ts",
            "shoal/src/jeweler.ts",
            &[
                "shoal/src/stones/jasper.ts",
                "shoal/src/other/stones/jasper.ts",
            ][..],
        ),
    ] {
        let mut query = args(target, true);
        query.root = Some(importers_fixture_root("citrine-shadow"));
        assert_eq!(
            compute(&query).unwrap().direct_importers,
            [reader],
            "{target}"
        );
        for path in shadowed {
            query.file = path.into();
            assert!(
                compute(&query).unwrap().direct_importers.is_empty(),
                "{path}"
            );
        }
    }
}

#[test]
fn tests_flag_adds_impacted_tests() {
    let report = compute(&args("util.ts", true)).unwrap();
    assert_eq!(
        report.direct_importers,
        ["barrel.ts", "broken.ts", "consumer.ts"]
    );
    let impact = report.test_impact.expect("test impact present");
    assert_eq!(impact.count, 1);
    assert_eq!(impact.tests, vec!["consumer.test.ts".to_string()]);
}

#[test]
fn tests_flag_does_not_broaden_direct_importers_to_runner_scoped_aliases() {
    let root = importers_fixture_root("tests-scoped-alias");
    let base = ImportersArgs {
        file: PathBuf::from("packages/unit/src/subject.ts"),
        tests: false,
        root: Some(root),
        tsconfig: None,
        format: None,
        json: false,
    };
    let ordinary = compute(&base).unwrap();
    assert!(ordinary.direct_importers.is_empty());
    assert_eq!(ordinary.dependents_count, 0);

    let with_tests = compute(&ImportersArgs {
        tests: true,
        ..base
    })
    .unwrap();
    assert_eq!(with_tests.direct_importers, ordinary.direct_importers);
    assert_eq!(with_tests.dependents_count, ordinary.dependents_count);
    assert_eq!(
        serde_json::to_value(&with_tests.diagnostics).unwrap(),
        serde_json::to_value(&ordinary.diagnostics).unwrap()
    );
    let impact = with_tests.test_impact.expect("test impact present");
    assert_eq!(impact.tests, ["packages/unit/tests/owner.test.ts"]);
}

#[test]
fn tests_flag_surfaces_strict_vitest_discovery_errors() {
    let root = test_plan_fixture_root("impact-invalid-vitest-discovery");
    let result = compute(&ImportersArgs {
        file: PathBuf::from("src/Service.cs"),
        tests: true,
        root: Some(root),
        tsconfig: None,
        format: None,
        json: false,
    });
    let error = match result {
        Err(error) => error,
        Ok(_) => panic!("invalid Vitest discovery must fail the impact graph"),
    };

    let detail = format!("{error:#}");
    assert!(detail.contains("error parsing glob"), "{detail}");
}

#[test]
fn renders_human_format_with_test_impact() {
    let report = compute(&args("util.ts", true)).unwrap();
    let mut human = Vec::new();
    render(&report, Format::Human, &mut human).unwrap();
    let text = String::from_utf8(human).unwrap();
    assert!(text.contains("util.ts (3 dependents)"));
    assert!(text.contains("impacts 1 tests:"));
    assert!(text.contains("consumer.test.ts"));
}

#[test]
fn skipped_import_plans_preserve_direct_importers_with_test_impact() {
    ensure_hooks();
    let root = test_plan_fixture_root("fern-skipped-imports");
    for (config, direct, tests) in [
        (
            None,
            vec!["app/fixtures/stem.ts"],
            vec!["app/grove.test.ts"],
        ),
        (
            Some("enabled.yml"),
            vec!["app/fixtures/stem.ts", "app/target/ash.ts"],
            vec!["app/canopy.test.ts", "app/grove.test.ts"],
        ),
        (Some("excluded.yml"), vec![], vec![]),
    ] {
        let config = config.map(|file| root.join(file));
        let query = |tests| {
            let mut input = args("app/leaf.ts", tests);
            input.root = Some(root.clone());
            compute_with_config(&input, config.as_deref()).unwrap()
        };
        let ordinary = query(false);
        let expanded = query(true);
        assert_eq!(ordinary.direct_importers, direct, "{config:?}");
        assert_eq!(expanded.direct_importers, ordinary.direct_importers);
        assert_eq!(expanded.dependents_count, ordinary.dependents_count);
        assert_eq!(expanded.test_impact.unwrap().tests, tests, "{config:?}");
    }
}

fn test_case_root(name: &str) -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases")
            .join(name),
    )
}

#[test]
fn importers_with_tests_matches_direct_importers_and_diagnostics() {
    use no_mistakes_core::codebase::queries::importers::run_json;

    ensure_hooks();
    let run = |root: PathBuf, file: &str, tests: bool| -> serde_json::Value {
        let json = run_json(ImportersArgs {
            file: PathBuf::from(file),
            tests,
            root: Some(root),
            tsconfig: None,
            format: None,
            json: true,
        })
        .expect("importers run_json");
        serde_json::from_str(&json).unwrap()
    };

    let alias_root = test_case_root("component-alias-and-routes");
    let plain = run(alias_root.clone(), "src/pigment.ts", false);
    let with_tests = run(alias_root, "src/pigment.ts", true);
    assert_eq!(with_tests["directImporters"], plain["directImporters"]);
    assert_eq!(with_tests["dependentsCount"], plain["dependentsCount"]);
    assert!(
        plain["directImporters"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "src/components/Panel.vue"),
        "expected src/components/Panel.vue in {plain}"
    );
    assert!(
        with_tests["testImpact"]["tests"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "src/display.test.ts"),
        "expected src/display.test.ts in {with_tests}"
    );

    let gaps_root = test_case_root("component-gaps");
    let gaps_plain = run(gaps_root.clone(), "sample.ts", false);
    let gaps_tests = run(gaps_root, "sample.ts", true);
    assert_eq!(gaps_tests["partial"], gaps_plain["partial"]);
    assert_eq!(gaps_tests["incompleteFiles"], gaps_plain["incompleteFiles"]);
    assert_eq!(gaps_plain["partial"], true);
    let mut rows: Vec<_> = gaps_tests["incompleteFiles"]
        .as_array()
        .expect("incompleteFiles array")
        .iter()
        .map(|item| {
            (
                item["file"].as_str().unwrap_or_default().to_owned(),
                item["reason"].as_str().unwrap_or_default().to_owned(),
            )
        })
        .collect();
    rows.sort();
    assert_eq!(
        rows,
        vec![
            ("Sketch.vue".into(), "component-resource-gap".into()),
            ("entry.ts".into(), "component-resource-gap".into()),
        ],
        "importers --tests component gaps"
    );
}

#[test]
fn jsdoc_importers_tests_preserves_gaps() {
    ensure_hooks();
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/jsdoc-imports/gaps"),
    );
    let without = no_mistakes_core::codebase::queries::importers::run_json(ImportersArgs {
        file: PathBuf::from("types.ts"),
        tests: false,
        root: Some(root.clone()),
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap();
    let with_tests = no_mistakes_core::codebase::queries::importers::run_json(ImportersArgs {
        file: PathBuf::from("types.ts"),
        tests: true,
        root: Some(root),
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap();
    let a: serde_json::Value = serde_json::from_str(&without).unwrap();
    let b: serde_json::Value = serde_json::from_str(&with_tests).unwrap();
    assert_eq!(a["partial"], true);
    assert_eq!(b["partial"], true);
    assert_eq!(a["incompleteFiles"], b["incompleteFiles"]);
}
