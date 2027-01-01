use super::*;
use crate::cli::Format;
use crate::codebase::queries::render::render;
use std::path::PathBuf;

#[path = "picked_tests.rs"]
mod picked_tests;

fn fixture_root(name: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis")
            .join(name)
            .join("fixture"),
    )
}

fn args(root: PathBuf, file: &str, export: &str) -> CallSitesArgs {
    CallSitesArgs {
        file: PathBuf::from(file),
        export_name: export.to_string(),
        root: Some(root),
        tsconfig: None,
        format: None,
        json: false,
    }
}

#[test]
fn collects_sites_with_callers_and_spread() {
    let report = compute(&args(fixture_root("queries"), "util.ts", "used")).unwrap();
    assert_eq!(report.call_sites.len(), 4);
    // Sorted by (file, line): broken.ts then three in consumer.ts.
    assert_eq!(report.call_sites[0].file, "broken.ts");
    assert_eq!(report.call_sites[0].caller.as_deref(), Some("broken"));

    let spread = report
        .call_sites
        .iter()
        .find(|site| site.has_spread)
        .unwrap();
    assert_eq!(spread.arg_count, 1);
    assert_eq!(spread.args, vec!["spread"]);

    // The top-level call has no enclosing function.
    assert!(report.call_sites.iter().any(|site| site.caller.is_none()));
}

#[test]
fn collects_optional_identifier_calls() {
    let fixture = crate::codebase::queries::test_support::materialize_root_fixture(
        "optional-identifier-call",
    );
    let root = crate::codebase::ts_resolver::normalize_path(fixture.path());
    let report = compute(&args(root, "target.ts", "used")).unwrap();

    assert_eq!(report.call_sites.len(), 1);
    assert_eq!(report.call_sites[0].file, "consumer.ts");
    assert_eq!(report.call_sites[0].line, 3);
}

#[test]
fn covers_every_argument_shape() {
    let json = run_json(args(fixture_root("queries-shapes"), "target.ts", "f")).unwrap();
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    let arg_lists: Vec<Vec<String>> = value["callSites"]
        .as_array()
        .unwrap()
        .iter()
        .map(|site| {
            site["args"]
                .as_array()
                .unwrap()
                .iter()
                .map(|a| a.as_str().unwrap().to_string())
                .collect()
        })
        .collect();
    assert!(arg_lists.contains(&vec!["string".into(), "string".into()]));
    assert!(arg_lists.contains(&vec!["number".into(), "number".into()]));
    assert!(arg_lists.contains(&vec!["boolean".into(), "null".into()]));
    assert!(arg_lists.contains(&vec!["identifier".into(), "object".into()]));
    assert!(arg_lists.contains(&vec!["array".into(), "arrow".into()]));
    assert!(arg_lists.contains(&vec!["call".into(), "arrow".into()]));
    assert!(arg_lists.contains(&vec!["other".into()]));
}

#[test]
fn export_without_importers_has_no_call_sites() {
    // `dead` is exported but never imported — exercises the no-importers branch.
    let report = compute(&args(fixture_root("queries"), "util.ts", "dead")).unwrap();
    assert!(report.call_sites.is_empty());
}

#[test]
fn reverse_preparation_parses_each_project_file_once() {
    let source = fixture_root("queries");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    crate::ast::begin_parse_count(&root);

    compute(&args(root.clone(), "util.ts", "used")).unwrap();

    let counts = crate::ast::finish_parse_count(&root);
    let files = crate::codebase::dependencies::graph::GraphFiles::from_files(
        crate::codebase::ts_source::discover_files(&root, &[]),
    )
    .indexable()
    .to_vec();
    assert_eq!(counts.len(), files.len(), "{counts:#?}");
    assert!(
        files.iter().all(|file| counts.get(file) == Some(&1)),
        "each source file must be parsed once: {counts:#?}"
    );
}

#[test]
fn follows_named_and_star_barrels_without_scanning_them() {
    let report = compute(&args(fixture_root("queries-reexport"), "mod.ts", "used")).unwrap();
    let files: Vec<&str> = report.call_sites.iter().map(|s| s.file.as_str()).collect();
    // Reached through the named barrel and the star barrel.
    assert!(files.contains(&"named-consumer.ts"));
    assert!(files.contains(&"star-consumer.ts"));
    // The barrel files themselves are never scanned, so their unrelated local
    // `used()` call is not reported.
    assert!(!files.contains(&"named-barrel.ts"));
}

#[test]
fn barrel_target_is_not_self_scanned() {
    // Querying the barrel's re-exported `used` must follow to consumers, not
    // scan the barrel's own unrelated local `used()` call.
    let report = compute(&args(
        fixture_root("queries-reexport"),
        "named-barrel.ts",
        "used",
    ))
    .unwrap();
    let files: Vec<&str> = report.call_sites.iter().map(|s| s.file.as_str()).collect();
    assert!(files.contains(&"named-consumer.ts"));
    assert!(!files.contains(&"named-barrel.ts"));
}

#[test]
fn unknown_export_is_rejected() {
    let error = compute(&args(fixture_root("queries"), "util.ts", "nope"))
        .err()
        .unwrap();
    assert!(error.to_string().contains("is not a value export"));
}

#[test]
fn type_only_export_is_rejected() {
    // `I` is an exported interface — not a runtime callee.
    let error = compute(&args(fixture_root("queries-kinds"), "kinds.ts", "I"))
        .err()
        .unwrap();
    assert!(error.to_string().contains("is not a value export"));
}

#[test]
fn surfaces_explicit_tsconfig_errors_from_reverse_preparation() {
    let root = fixture_root("symbols-output");
    let mut query = args(root.clone(), "src/utils.mts", "unused");
    query.tsconfig = Some(root.join("tsconfig-invalid.json"));

    let error = match compute(&query) {
        Err(error) => error,
        Ok(_) => panic!("explicit malformed tsconfig must fail preparation"),
    };

    assert!(format!("{error:#}").contains("tsconfig-invalid.json"));
}

#[test]
fn finds_default_export_callers() {
    // `def` is the declaration name of the default export; external callers
    // import it under `default`.
    let report = compute(&args(fixture_root("queries-reexport"), "mod.ts", "def")).unwrap();
    assert!(report
        .call_sites
        .iter()
        .any(|s| s.file == "default-consumer.ts"));
}

#[test]
fn accepts_default_as_export_name() {
    // Querying the literal `default` resolves the same default export.
    let report = compute(&args(fixture_root("queries-reexport"), "mod.ts", "default")).unwrap();
    assert!(report
        .call_sites
        .iter()
        .any(|s| s.file == "default-consumer.ts"));
}

#[test]
fn finds_callers_for_recovered_default_export() {
    let fixture = crate::codebase::queries::test_support::materialize_root_fixture(
        "recovered-target-symbols",
    );
    let root = crate::codebase::ts_resolver::normalize_path(fixture.path());

    let report = compute(&args(root, "target.ts", "default")).unwrap();

    assert!(report
        .call_sites
        .iter()
        .any(|site| site.file == "consumer.ts"));
}

#[test]
fn renders_formats_and_runs() {
    let report = compute(&args(fixture_root("queries"), "util.ts", "used")).unwrap();
    let mut human = Vec::new();
    render(&report, Format::Human, &mut human).unwrap();
    let text = String::from_utf8(human).unwrap();
    assert!(text.contains("util.ts#used"));
    assert!(text.contains("(top-level)"));
    assert!(text.contains("run(string, object)"));

    let mut paths = Vec::new();
    render(&report, Format::Paths, &mut paths).unwrap();
    assert!(String::from_utf8(paths).unwrap().contains("consumer.ts"));

    for format in [Format::Json, Format::Yml, Format::Md] {
        let mut buf = Vec::new();
        render(&report, format, &mut buf).unwrap();
        assert!(!buf.is_empty());
    }
    let _ = run(args(fixture_root("queries"), "util.ts", "used")).unwrap();
}

#[test]
fn call_site_text_writers_surface_io_errors() {
    let used = compute(&args(fixture_root("queries"), "util.ts", "used")).unwrap();
    let dead = compute(&args(fixture_root("queries"), "util.ts", "dead")).unwrap();
    crate::codebase::queries::render::tests::assert_report_writers_surface_io_errors(&[
        &used, &dead,
    ]);
}

#[test]
fn resolves_namespace_lexical_aliases_and_shadowed_bindings() {
    let fixture =
        crate::codebase::queries::test_support::materialize_root_fixture("resolved-call-sites");
    let root = crate::codebase::ts_resolver::normalize_path(fixture.path());
    let report = compute(&args(root, "target.ts", "used")).unwrap();
    let sites: Vec<_> = report
        .call_sites
        .iter()
        .map(|site| (site.file.as_str(), site.line))
        .collect();
    assert_eq!(
        sites,
        vec![
            ("consumer.ts", 3),
            ("consumer.ts", 4),
            ("consumer.ts", 6),
            ("consumer.ts", 8),
            ("consumer.ts", 9),
            ("consumer.ts", 21),
            ("consumer.ts", 21),
            ("consumer.ts", 22),
            ("consumer.ts", 29),
            ("consumer.ts", 33),
            ("target.ts", 3)
        ]
    );
    assert_eq!(report.call_sites[0].args, vec!["number"]);
    assert_eq!(report.call_sites[1].args, vec!["string"]);
}

#[test]
fn renamed_export_selects_the_same_callable_as_its_declaration() {
    let fixture =
        crate::codebase::queries::test_support::materialize_root_fixture("resolved-call-sites");
    let root = crate::codebase::ts_resolver::normalize_path(fixture.path());
    let declared = run_json(args(root.clone(), "target.ts", "used")).unwrap();
    let renamed = run_json(args(root, "target.ts", "exposed")).unwrap();
    let declared: serde_json::Value = serde_json::from_str(&declared).unwrap();
    let renamed: serde_json::Value = serde_json::from_str(&renamed).unwrap();
    assert_eq!(declared["callSites"], renamed["callSites"]);
}

#[test]
fn explicit_value_export_shadows_anonymous_star_forwarding() {
    let fixture =
        crate::codebase::queries::test_support::materialize_root_fixture("resolved-call-sites");
    let root = crate::codebase::ts_resolver::normalize_path(fixture.path());
    let report = compute(&args(root, "star-shadow.ts", "used")).unwrap();
    assert_eq!(report.call_sites.len(), 1);
    assert_eq!(report.call_sites[0].file, "consumer.ts");
    assert_eq!(report.call_sites[0].line, 31);
}

#[test]
fn skipped_calls_and_unknown_candidate_relevance_are_reported() {
    let report = compute(&args(
        fixture_root("queries-incomplete"),
        "target.ts",
        "unknown",
    ))
    .unwrap();
    assert!(report.call_sites.is_empty());
    let json = serde_json::to_value(&report).unwrap();
    assert_eq!(json["partial"], true);
    let files = json["incompleteFiles"].as_array().unwrap();
    assert_eq!(files.len(), 2);
    assert_eq!(files[0]["file"], "broken.ts");
    assert_eq!(files[1]["file"], "unrelated.ts");
    assert!(files.iter().all(|file| file["reason"] == "parse-error"));
    let mut human = Vec::new();
    render(&report, Format::Human, &mut human).unwrap();
    assert!(String::from_utf8(human)
        .unwrap()
        .contains("Partial analysis"));
    crate::codebase::queries::render::tests::assert_report_writers_surface_io_errors(&[&report]);
}

#[test]
fn language_reference_sites_render_without_call_arguments() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/lang-frontends/language-symbols");
    let report = compute(&CallSitesArgs {
        file: PathBuf::from("python/greeter.py"),
        export_name: "Greeter".to_string(),
        root: Some(root),
        tsconfig: None,
        format: Some(Format::Human),
        json: false,
    })
    .unwrap();
    assert!(!report.call_sites.is_empty());
    assert!(report.call_sites.iter().all(|site| site.reference_only));
    let mut human = Vec::new();
    render(&report, Format::Human, &mut human).unwrap();
    let text = String::from_utf8(human).unwrap();
    assert!(text.contains("reference"), "{text}");
    crate::codebase::queries::render::tests::assert_report_writers_surface_io_errors(&[&report]);
}

#[test]
fn finds_calls_through_type_wrapped_function_initializers() {
    for (name, line) in [("paint", 2), ("tint", 3)] {
        let report = compute(&args(fixture_root("asserted-callable"), "target.ts", name)).unwrap();
        assert_eq!(report.call_sites.len(), 1, "{name}");
        assert_eq!(report.call_sites[0].file, "consumer.ts");
        assert_eq!(report.call_sites[0].line, line);
    }
}

#[test]
fn chained_method_arguments_belong_only_to_the_method() {
    let report = compute(&args(
        fixture_root("chained-harvest"),
        "orchard.ts",
        "harvest",
    ))
    .unwrap();
    let calls: Vec<_> = report
        .call_sites
        .iter()
        .map(|site| (site.file.as_str(), site.line, site.arg_count))
        .collect();
    assert_eq!(
        calls,
        [("basket.ts", 2, 0), ("press.ts", 2, 1), ("press.ts", 3, 2)]
    );
}

#[test]
fn callable_queries_accept_a_proven_star_export() {
    let root = fixture_root("star-meadow");
    let report = compute(&args(root.clone(), "meadow.ts", "gather")).unwrap();
    assert_eq!(report.call_sites.len(), 1);
    assert_eq!(report.call_sites[0].file, "bloom.ts");
    assert!(compute(&args(root, "meadow.ts", "missing")).is_err());
}

#[test]
fn factory_calls_follow_the_exported_binding_without_conflating_instances() {
    let root = fixture_root("factory-call-sites");
    let report = compute(&args(root, "styles.ts", "button")).unwrap();
    let sites: Vec<_> = report
        .call_sites
        .iter()
        .map(|site| (site.file.as_str(), site.line))
        .collect();
    assert_eq!(sites, [("page.ts", 3), ("styles.ts", 8)]);
}

#[test]
fn a_factory_results_own_call_method_is_not_a_direct_invocation() {
    let root = fixture_root("factory-call-sites");
    let report = compute(&args(root, "client.ts", "client")).unwrap();
    assert!(report.call_sites.is_empty());
}

#[test]
fn factory_calls_through_namespaces_follow_barrels_and_exclude_shadows() {
    let root = fixture_root("namespace-factory");
    let report = compute(&args(root.clone(), "styles.ts", "button")).unwrap();
    let sites: Vec<_> = report
        .call_sites
        .iter()
        .map(|site| (site.file.as_str(), site.line))
        .collect();
    assert_eq!(sites, [("named.ts", 2), ("ns.ts", 2), ("via.ts", 2)]);
    let replaced = compute(&args(root, "styles.ts", "replaced")).unwrap();
    assert!(replaced.call_sites.is_empty());
}

#[test]
fn recursive_returns_do_not_block_an_unrelated_query() {
    let root = fixture_root("recursive-returns");
    let report = compute(&args(root, "query.ts", "query")).unwrap();
    assert!(report.call_sites.is_empty());
    assert!(!report.diagnostics.is_partial());
}

#[test]
fn mutual_recursive_returns_preserve_only_the_direct_call() {
    let root = fixture_root("mutual-returns");
    let report = compute(&args(root, "query.ts", "query")).unwrap();
    // The known return comes first in left and last among the branches in right.
    // Neither factory agrees on query across all its returns.
    assert_eq!(report.call_sites.len(), 1);
    assert_eq!(report.call_sites[0].file, "other.ts");
    assert_eq!(report.call_sites[0].line, 29);
    assert!(!report.diagnostics.is_partial());
}

#[test]
fn constructor_sites_preserve_arguments_and_exclude_shadowed_names() {
    let fixture =
        crate::codebase::queries::test_support::materialize_root_fixture("constructor-sites");
    let root = crate::codebase::ts_resolver::normalize_path(fixture.path());
    let report = compute(&args(root, "target.ts", "Fault")).unwrap();
    let sites = report.call_sites;
    assert_eq!(sites.len(), 3);
    assert_eq!(sites[0].file, "consumer.ts");
    assert_eq!(sites[0].line, 5);
    assert_eq!(sites[0].caller.as_deref(), Some("fail"));
    assert!(sites[0].has_spread);
    assert_eq!(sites[0].args, ["spread"]);
    assert_eq!(sites[1].line, 6);
    assert_eq!(sites[1].args, ["string"]);
    assert_eq!(sites[2].file, "target.ts");
    assert_eq!(sites[2].line, 2);
}

#[test]
fn factory_constructor_sites_follow_imports_and_exclude_local_classes() {
    let fixture = crate::codebase::queries::test_support::materialize_root_fixture(
        "factory-constructor-sites",
    );
    let root = crate::codebase::ts_resolver::normalize_path(fixture.path());
    let report = compute(&args(root.clone(), "target.ts", "Paint")).unwrap();
    assert!(!report.diagnostics.is_partial());
    let expected = [
        ("default.ts", 4, Some("makeDefault"), 1, vec!["string"]),
        ("named.ts", 4, Some("makeNamed"), 1, vec!["string"]),
        ("renamed.ts", 4, Some("makeRenamed"), 1, vec!["string"]),
        ("via-barrel.ts", 5, Some("makeViaBarrel"), 1, vec!["string"]),
        ("via-barrel.ts", 6, Some("makeViaBarrel"), 1, vec!["string"]),
    ];
    let actual: Vec<_> = report
        .call_sites
        .iter()
        .map(|site| {
            (
                site.file.as_str(),
                site.line,
                site.caller.as_deref(),
                site.arg_count,
                site.args.clone(),
            )
        })
        .collect();
    assert_eq!(actual, expected);

    let expected_locs: Vec<_> = expected
        .iter()
        .map(|(file, line, ..)| (*file, *line))
        .collect();
    for (file, export) in [("target.ts", "default"), ("barrel.ts", "Paint")] {
        let report = compute(&args(root.clone(), file, export)).unwrap();
        assert!(!report.diagnostics.is_partial(), "{file}#{export}");
        let locs: Vec<_> = report
            .call_sites
            .iter()
            .map(|site| (site.file.as_str(), site.line))
            .collect();
        assert_eq!(locs, expected_locs, "{file}#{export}");
    }
}
