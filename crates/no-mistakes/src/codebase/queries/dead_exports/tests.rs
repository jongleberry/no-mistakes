use super::*;
use crate::cli::Format;
use crate::codebase::queries::render::render;
use std::path::PathBuf;

mod jsdoc;
mod tanstack;
mod tanstack_generated;
pub(super) fn compute(args: &DeadExportsArgs) -> Result<DeadExportsReport> {
    compute_with_config(args, None)
}
fn fixture_root() -> PathBuf {
    named_fixture("queries")
}
pub(super) fn named_fixture(name: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis")
            .join(name)
            .join("fixture"),
    )
}

pub(super) fn args(file: &str, names: &[&str]) -> DeadExportsArgs {
    DeadExportsArgs {
        file: PathBuf::from(file),
        names: names.iter().map(|name| name.to_string()).collect(),
        root: Some(fixture_root()),
        tsconfig: None,
        format: None,
        json: false,
    }
}

#[test]
fn detects_dead_export_across_all_exports() {
    let json = run_json(args("util.ts", &[])).unwrap();
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value["anyDead"], true);
    let results = value["results"].as_array().unwrap();
    assert_eq!(results.len(), 3);
    let dead = results.iter().find(|r| r["name"] == "dead").unwrap();
    assert_eq!(dead["referenced"], false);
    assert_eq!(dead["importerCount"], 0);
}

#[test]
fn wildcard_and_default_imports_count_as_references() {
    // `used` is referenced only via a star re-export and a namespace import
    // (both indexed under `*`); the default export is referenced under
    // `default`. None should be reported dead.
    let report = compute(&DeadExportsArgs {
        file: PathBuf::from("mod.ts"),
        names: Vec::new(),
        root: Some(named_fixture("queries-reexport")),
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap();
    assert!(!report.any_dead);
    let used = report.results.iter().find(|r| r.name == "used").unwrap();
    assert!(
        used.referenced,
        "used should be referenced via wildcard imports"
    );
    // The default export (declaration name `def`) is referenced under `default`.
    assert!(report
        .results
        .iter()
        .any(|r| r.referenced && r.name != "used"));
}

#[test]
fn namespace_reexport_keeps_default_alive() {
    // `export * as api` exposes `api.default`, so the default is referenced even
    // though an anonymous `export *` would not forward it.
    let report = compute(&DeadExportsArgs {
        file: PathBuf::from("nsx.ts"),
        names: Vec::new(),
        root: Some(named_fixture("queries-reexport")),
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap();
    assert!(!report.any_dead);
}

#[test]
fn star_barrel_does_not_keep_default_alive() {
    // `lonely`'s default is only seen by an `export *` barrel, which does not
    // forward defaults — so it is dead.
    let report = compute(&DeadExportsArgs {
        file: PathBuf::from("lonely.ts"),
        names: Vec::new(),
        root: Some(named_fixture("queries-reexport")),
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap();
    assert!(report.any_dead);
}

#[test]
fn explicit_literal_default_counts_namespace_use() {
    // `dead-exports nsdef.ts default` must normalize to the default export, whose
    // only reference is a namespace import (`n.default()`).
    let report = compute(&DeadExportsArgs {
        file: PathBuf::from("nsdef.ts"),
        names: vec!["default".to_string()],
        root: Some(named_fixture("queries-reexport")),
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap();
    assert!(report.results[0].referenced);
}

#[test]
fn explicit_default_display_name_is_normalized() {
    // Passing the declaration name `def` (as shown by exports-of) must still
    // resolve the default export's importers.
    let report = compute(&DeadExportsArgs {
        file: PathBuf::from("mod.ts"),
        names: vec!["def".to_string()],
        root: Some(named_fixture("queries-reexport")),
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap();
    assert!(report.results[0].referenced);
}

#[test]
fn explicit_names_all_referenced() {
    let report = compute(&args("util.ts", &["used", "helper"])).unwrap();
    assert!(!report.any_dead);
    assert!(report.results.iter().all(|result| result.referenced));
}

#[test]
fn explicit_unknown_name_is_not_a_dead_export() {
    let err = compute(&args("util.ts", &["used", "removed"]))
        .err()
        .unwrap();
    assert_eq!(err.to_string(), "util.ts exports no `removed`");
}

#[test]
fn deleted_name_ignores_wildcard_importers() {
    let error = compute(&DeadExportsArgs {
        file: PathBuf::from("mod.ts"),
        names: vec!["removed".to_string()],
        root: Some(named_fixture("queries-reexport")),
        tsconfig: None,
        format: None,
        json: false,
    })
    .err()
    .unwrap();
    assert_eq!(error.to_string(), "mod.ts exports no `removed`");
}

#[test]
fn renders_formats_runs_and_exit_codes() {
    let report = compute(&args("util.ts", &[])).unwrap();
    let mut human = Vec::new();
    render(&report, Format::Human, &mut human).unwrap();
    let text = String::from_utf8(human).unwrap();
    assert!(text.contains("dead: DEAD"));
    assert!(text.contains("used: referenced (3)"));

    let mut paths = Vec::new();
    render(&report, Format::Paths, &mut paths).unwrap();
    assert_eq!(String::from_utf8(paths).unwrap(), "dead\n");

    for format in [Format::Json, Format::Yml, Format::Md] {
        let mut buf = Vec::new();
        render(&report, format, &mut buf).unwrap();
        assert!(!buf.is_empty());
    }

    let _dead = run(args("util.ts", &[])).unwrap();
    let _alive = run(args("util.ts", &["used"])).unwrap();
    let _ = compute(&args("util.ts", &[])).unwrap().exit_code();
    let _ = compute(&args("util.ts", &["used"])).unwrap().exit_code();
}

#[test]
fn dead_export_text_writers_surface_io_errors() {
    let dead = compute(&args("util.ts", &[])).unwrap();
    let alive = compute(&args("util.ts", &["used"])).unwrap();
    crate::codebase::queries::render::tests::assert_report_writers_surface_io_errors(&[
        &dead, &alive,
    ]);
}

#[test]
fn partial_dead_export_verdict_is_qualified_in_human_output() {
    let mut query = args("target.ts", &["unused"]);
    query.root = Some(
        fixture_root()
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("queries-incomplete/fixture"),
    );
    let report = compute(&query).unwrap();
    assert!(report.any_dead);
    assert_eq!(report.exit_code(), ExitCode::FAILURE);
    let mut human = Vec::new();
    render(&report, Format::Human, &mut human).unwrap();
    let text = String::from_utf8(human).unwrap();
    assert!(text.contains("no known importers (partial analysis)"));
    assert!(!text.contains(": DEAD"));
    let mut paths = Vec::new();
    render(&report, Format::Paths, &mut paths).unwrap();
    assert_eq!(String::from_utf8(paths).unwrap(), "unused\n");
    crate::codebase::queries::render::tests::assert_report_writers_surface_io_errors(&[&report]);
}

#[test]
fn namespace_import_marks_unread_named_export_referenced() {
    let root = named_fixture("queries-reexport");
    let ns_report = compute(&DeadExportsArgs {
        file: PathBuf::from("ns-unread.ts"),
        names: Vec::new(),
        root: Some(root.clone()),
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap();
    assert!(!ns_report.any_dead);
    for name in ["readFn", "unreadFn"] {
        let row = ns_report.results.iter().find(|r| r.name == name).unwrap();
        assert!(
            row.referenced,
            "{name} should stay conservatively referenced"
        );
        assert_eq!(row.importer_count, 1);
    }

    let dead_report = compute(&DeadExportsArgs {
        file: PathBuf::from("ns-unread-dead.ts"),
        names: Vec::new(),
        root: Some(root),
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap();
    assert!(dead_report.any_dead);
    assert_eq!(dead_report.exit_code(), ExitCode::FAILURE);
    assert_eq!(dead_report.results[0].name, "unusedFn");
    assert!(!dead_report.results[0].referenced);
}

fn glob_args(file: &str) -> DeadExportsArgs {
    DeadExportsArgs {
        file: PathBuf::from(file),
        names: Vec::new(),
        root: Some(named_fixture("queries-glob")),
        tsconfig: None,
        format: None,
        json: false,
    }
}

fn glob_report(file: &str) -> DeadExportsReport {
    compute(&glob_args(file)).unwrap()
}

#[test]
fn import_meta_glob_marks_matched_exports_referenced() {
    for file in [
        "lazy/modules/report.ts",
        "eager/modules/report.ts",
        "array/modules/first.ts",
        "array/modules/second.ts",
        "negated/modules/kept.ts",
        "star/modules/report.ts",
        "query/modules/asset.ts",
        "empty-import/modules/report.ts",
    ] {
        let report = glob_report(file);
        assert!(
            !report.any_dead,
            "{file} should be referenced through import.meta.glob"
        );
        assert_eq!(report.results[0].importer_count, 1);
    }
}

#[test]
fn import_meta_glob_negation_leaves_excluded_file_dead() {
    let report = glob_report("negated/modules/skipped.ts");
    assert!(report.any_dead);
    assert!(!report.results[0].referenced);
}

#[test]
fn import_meta_glob_import_option_reads_only_the_named_export() {
    let report = glob_report("named/modules/page.ts");
    assert!(report.any_dead);
    let title = report.results.iter().find(|r| r.name == "title").unwrap();
    let unused = report.results.iter().find(|r| r.name == "unused").unwrap();
    assert!(title.referenced);
    assert!(!unused.referenced);
    let report = glob_report("default/modules/page.ts");
    let referenced = |name| {
        report
            .results
            .iter()
            .find(|r| r.name == name)
            .unwrap()
            .referenced
    };
    assert!(referenced("default"));
    assert!(!referenced("unused"));
}

#[test]
fn import_meta_glob_never_matched_file_stays_dead() {
    let report = glob_report("clean/modules/dead.ts");
    assert!(report.any_dead);
    assert!(!report.diagnostics.is_partial());
}

#[test]
fn unreadable_glob_pattern_is_partial_not_dead() {
    let mut query = glob_args("unreadable/modules/hidden.ts");
    query.root = Some(named_fixture("queries-glob-unreadable"));
    let report = compute(&query).unwrap();
    assert!(report.diagnostics.is_partial());
    let mut human = Vec::new();
    render(&report, Format::Human, &mut human).unwrap();
    let text = String::from_utf8(human).unwrap();
    assert!(text.contains("no known importers (partial analysis)"));
    assert!(!text.contains(": DEAD"));
}

#[test]
fn unresolvable_alias_glob_is_partial_not_dead() {
    let mut query = glob_args("alias/modules/hidden.ts");
    query.root = Some(named_fixture("queries-glob-unreadable"));
    let report = compute(&query).unwrap();
    assert!(report.diagnostics.is_partial());
    let mut human = Vec::new();
    render(&report, Format::Human, &mut human).unwrap();
    let text = String::from_utf8(human).unwrap();
    assert!(text.contains("unresolved-glob"));
    assert!(!text.contains(": DEAD"));
}

fn generated_fixture(name: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/generated-sources")
            .join(name),
    )
}

#[test]
fn generated_sources_header_marker_marks_exports_and_preserves_exit_status() {
    let report = compute(&DeadExportsArgs {
        file: PathBuf::from("gen/cup_pb.ts"),
        names: Vec::new(),
        root: Some(generated_fixture("protobuf")),
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap();
    assert!(report.generated);
    assert!(report.any_dead);
    assert_eq!(report.exit_code(), ExitCode::FAILURE);
    assert!(report.results.iter().all(|row| row.generated));
    let mut human = Vec::new();
    render(&report, Format::Human, &mut human).unwrap();
    let text = String::from_utf8(human).unwrap();
    assert!(
        text.contains("file_cup: DEAD (generated; edit generator inputs and regenerate"),
        "{text}"
    );
    assert!(
        text.contains("CupSchema: referenced (1) [generated]"),
        "{text}"
    );

    let hand_written = compute(&DeadExportsArgs {
        file: PathBuf::from("brew.ts"),
        names: Vec::new(),
        root: Some(generated_fixture("protobuf")),
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap();
    assert!(!hand_written.generated);
    assert!(hand_written.results.iter().all(|row| !row.generated));
}

#[test]
fn generated_sources_declared_output_without_marker_marks_exports() {
    let json = run_json(DeadExportsArgs {
        file: PathBuf::from("types.ts"),
        names: Vec::new(),
        root: Some(generated_fixture("declared-no-marker")),
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap();
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value["generated"], true);
    assert_eq!(value["anyDead"], true);
    for row in value["results"].as_array().unwrap() {
        assert_eq!(row["generated"], true, "{row}");
    }
}

#[test]
fn generated_sources_invalid_config_fails_immediately() {
    let err = run_json(DeadExportsArgs {
        file: PathBuf::from("index.ts"),
        names: Vec::new(),
        root: Some(generated_fixture("invalid-config")),
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap_err()
    .to_string();
    assert!(
        err.contains("generatedSources[0].inputs must list at least one"),
        "{err}"
    );
    assert!(
        err.contains("add the schema, spec, or generator config paths"),
        "{err}"
    );
}

#[test]
fn blank_comment_before_output_keeps_go_example() {
    let names = ["Example_blank", "Example_block", "Example_slash"];
    let mut query = args("blank_test.go", &names);
    let root = crate::test_support::materialize_retained_exports("order");
    query.root = Some(root.path().to_owned());
    let report = compute(&query).unwrap();
    let reasons: Vec<_> = report.results.iter().map(|r| r.reason).collect();
    assert_eq!(reasons, [Some("go-test"), Some("go-test"), None]);
}

#[test]
fn unread_vitest_projects_keep_possible_config_with_one_parse() {
    let mut query = args("nested/vitest.config.ts", &["default"]);
    let copy = crate::test_support::materialize_retained_exports("vitest-dynamic");
    let root = copy.path().canonicalize().unwrap();
    query.root = Some(root.clone());
    crate::ast::begin_parse_count(&root);
    let report = compute(&query).unwrap();
    let counts = crate::ast::finish_parse_count(&root);
    assert_eq!(
        (
            report.any_dead,
            report.results[0].uncertain,
            counts.get(&root.join("vitest.config.ts")).copied()
        ),
        (false, true, Some(1))
    );
}

#[test]
fn vitest_selected_default_by_local_name() {
    let mut query = args("vitest.config.ts", &["config"]);
    let root = crate::test_support::materialize_retained_exports("vitest-names");
    query.root = Some(root.path().to_owned());
    let report = compute(&query).unwrap();
    assert_eq!(report.results[0].reason, Some("vitest-config"));
}

#[test]
fn vitest_unknown_projects_only_affect_config_names() {
    for (file, possible) in [("Button.tsx", false), ("vite.unit.config.ts", true)] {
        let mut query = args(file, &["default"]);
        let root = crate::test_support::materialize_retained_exports("vitest-names");
        query.root = Some(root.path().to_owned());
        let report = compute(&query).unwrap();
        assert_eq!(report.any_dead, !possible, "{file}");
        assert_eq!(report.results[0].uncertain, possible, "{file}");
    }
}
