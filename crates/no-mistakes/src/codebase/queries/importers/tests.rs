use super::*;
use crate::cli::Format;
use crate::codebase::queries::render::render;
use std::path::PathBuf;
use std::sync::Arc;

fn compute(args: &ImportersArgs) -> Result<ImportersReport> {
    compute_with_config(args, None)
}

fn fixture_root() -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/queries/fixture"),
    )
}

fn importers_fixture_root(name: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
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
fn covering_imports_honor_paths_before_the_nested_base_url() {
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
        let mut query = args(target, false);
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
fn covering_imports_keep_inherited_root_paths_alongside_the_nested_base_url() {
    let mut query = args("shared/amber.ts", false);
    query.root = Some(importers_fixture_root("amber-inheritance"));
    assert_eq!(
        compute(&query).unwrap().direct_importers,
        ["lagoon/reader.ts", "reef/reader.ts"]
    );
    query.file = "reef/coral.ts".into();
    assert_eq!(
        compute(&query).unwrap().direct_importers,
        ["reef/reader.ts"]
    );
}

#[test]
fn covering_imports_respect_nested_base_url_and_forced_config() {
    let mut query = args("reef/src/pearl.ts", false);
    query.root = Some(importers_fixture_root("pearl-owner"));
    assert_eq!(
        compute(&query).unwrap().direct_importers,
        ["reef/src/deep/shell.ts"]
    );
    query.tsconfig = Some("tsconfig.json".into());
    assert!(compute(&query).unwrap().direct_importers.is_empty());
}

#[test]
fn covering_imports_include_the_referenced_json_module() {
    let mut query = args("fixtures/quartz.json", false);
    query.root = Some(importers_fixture_root("quartz-data"));
    assert_eq!(compute(&query).unwrap().direct_importers, ["stone.ts"]);
    query.file = "fixtures/unused.json".into();
    assert!(compute(&query).unwrap().direct_importers.is_empty());
}

#[test]
fn lists_direct_importers_and_count() {
    let json = run_json(args("util.ts", false)).unwrap();
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(
        value["directImporters"],
        serde_json::json!(["barrel.ts", "broken.ts", "consumer.ts"])
    );
    assert_eq!(value["dependentsCount"], 3);
    assert!(value.get("testImpact").is_none());
}

#[test]
fn reverse_query_discovers_and_parses_each_file_once() {
    let observer = crate::diagnostics::InvocationObserver::new(true);
    let _guard = crate::diagnostics::InvocationGuard::install(Arc::clone(&observer));

    compute(&args("util.ts", false)).unwrap();

    let work = observer.snapshot().work;
    assert_eq!(work["discovery.roots"], 1, "{work:#?}");
    assert_eq!(work["symbol_index.builds"], 1, "{work:#?}");
    assert_eq!(work["parse.requests"], work["parse.files"], "{work:#?}");
}

#[test]
fn reverse_queries_follow_typescript_targets_for_mixed_type_imports() {
    let root = importers_fixture_root("dual-type-target");
    let base = ImportersArgs {
        file: PathBuf::from("packages/api/types.ts"),
        tests: false,
        root: Some(root.clone()),
        tsconfig: None,
        format: None,
        json: false,
    };
    let type_expected = [
        "src/import-consumer.ts",
        "src/reexport-consumer.ts",
        "src/type-import-consumer.ts",
        "src/type-reexport-consumer.ts",
    ];

    let type_report = compute(&base).unwrap();
    assert_eq!(type_report.direct_importers, type_expected);
    assert_eq!(type_report.dependents_count, type_expected.len());

    let runtime_report = compute(&ImportersArgs {
        file: PathBuf::from("packages/api/runtime.ts"),
        ..base
    })
    .unwrap();
    let runtime_expected = ["src/import-consumer.ts", "src/reexport-consumer.ts"];
    assert_eq!(runtime_report.direct_importers, runtime_expected);
    assert_eq!(runtime_report.dependents_count, runtime_expected.len());
}

#[test]
fn covering_imports_use_the_nested_alias_for_imports_and_reexports() {
    let fixture =
        crate::codebase::queries::test_support::materialize_root_fixture("nested-target-alias");
    let root = crate::codebase::ts_resolver::normalize_path(fixture.path());
    let report = compute(&ImportersArgs {
        file: PathBuf::from("nested/src/value.ts"),
        tests: false,
        root: Some(root),
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap();

    assert_eq!(
        report.direct_importers,
        ["nested/src/alias-consumer.ts", "nested/src/barrel.ts"]
    );
    assert_eq!(report.dependents_count, 2);
}

#[test]
fn renders_formats_and_runs() {
    let report = compute(&args("util.ts", false)).unwrap();
    let mut paths = Vec::new();
    render(&report, Format::Paths, &mut paths).unwrap();
    assert!(String::from_utf8(paths).unwrap().contains("barrel.ts"));

    for format in [Format::Json, Format::Yml, Format::Md] {
        let mut buf = Vec::new();
        render(&report, format, &mut buf).unwrap();
        assert!(!buf.is_empty());
    }

    // Human render without --tests: the test-impact section is omitted.
    let mut human = Vec::new();
    render(&report, Format::Human, &mut human).unwrap();
    let text = String::from_utf8(human).unwrap();
    assert!(text.contains("util.ts (3 dependents)"));
    assert!(!text.contains("impacts"));

    let _ = run(args("util.ts", false)).unwrap();
}

#[test]
fn importer_text_writers_surface_io_errors() {
    let without_tests = compute(&args("util.ts", false)).unwrap();
    let mut with_tests = compute(&args("util.ts", false)).unwrap();
    with_tests.test_impact = Some(TestImpact {
        count: 1,
        tests: vec!["consumer.test.ts".to_string()],
    });
    crate::codebase::queries::render::tests::assert_report_writers_surface_io_errors(&[
        &with_tests,
        &without_tests,
    ]);
}

#[test]
fn expired_deadline_rejects_output_before_rendering() {
    let report = compute(&args("util.ts", false)).unwrap();
    let _deadline = crate::invocation::install_test_deadline(std::time::Duration::ZERO).unwrap();
    let mut output = Vec::new();

    let error = render(&report, Format::Json, &mut output).unwrap_err();

    assert!(error.to_string().contains("timed out"));
    assert!(output.is_empty());
}

#[test]
fn opal_loads_include_type_expressions_and_leave_computed_loads_uncertain() {
    for (target, readers) in [
        ("opal.js", vec!["lazy.mjs", "start.mjs", "wake.cjs"]),
        ("prism.ts", vec!["hue.ts"]),
    ] {
        let mut query = args(target, false);
        query.root = Some(importers_fixture_root("opal-loads"));
        let report = compute(&query).unwrap();
        assert_eq!(report.direct_importers, readers);
        assert_eq!(report.dependents_count, readers.len());
        let json = serde_json::to_value(report).unwrap();
        assert_eq!(json["partial"], true);
        assert_eq!(json["incompleteFiles"][0]["file"], "unknown.ts");
        assert_eq!(json["incompleteFiles"][0]["reason"], "computed-import");
    }
}
