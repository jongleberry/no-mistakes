use super::super::regions::{display_name, scan, Scan};
use super::{ctx, project, Sink, Unanalyzable};
use std::path::Path;

pub(super) fn fixture(name: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/query-reached-per-item/language-region-bindings");
    std::fs::read_to_string(root.join(name)).unwrap()
}

fn assert_bindings(parsed: &Scan, expected: &[(&str, &str)]) {
    assert!(!parsed.unparseable);
    for (function, binding) in expected {
        assert!(
            parsed.shadows.iter().any(|(name, names)| {
                display_name(name) == *function && names.iter().any(|name| name == binding)
            }),
            "{function} is missing binding {binding}: {:?}",
            parsed.shadows
        );
    }
}

#[test]
fn rust_recognizes_import_groups_renames_and_nested_module_boundaries() {
    let parsed = scan(&fixture("import_bindings.rs"), "rs");
    assert_bindings(
        &parsed,
        &[
            ("check", "imported"),
            ("check", "second"),
            ("local", "fetch"),
            ("local", "*"),
        ],
    );
    assert!(parsed.shadows.iter().any(|(function, names)| {
        function.starts_with("check\0") && names.iter().any(|name| name == "*")
    }));
}

#[test]
fn python_recognizes_exception_patterns_and_scope_declarations() {
    let parsed = scan(&fixture("pattern_bindings.py"), "py");
    assert_bindings(
        &parsed,
        &[
            ("exception_binding", "fetch"),
            ("star_binding", "fetch"),
            ("mapping_binding", "fetch"),
            ("global_binding", "fetch"),
        ],
    );
    let nested = parsed
        .shadows
        .iter()
        .find(|(name, _)| display_name(name) == "nested")
        .unwrap();
    assert_eq!(
        nested
            .1
            .iter()
            .filter(|name| name.as_str() == "reload")
            .count(),
        2,
        "nonlocal declaration and enclosing assignment: {nested:?}"
    );
}

fn findings(file: &str) -> Vec<super::RuleFinding> {
    analyze_fixture("language-builtins", file)
}

fn analyze_fixture(directory: &str, file: &str) -> Vec<super::RuleFinding> {
    analyze_with_policy(directory, file, Unanalyzable::Advise)
}

fn analyze_with_policy(
    directory: &str,
    file: &str,
    policy: Unanalyzable,
) -> Vec<super::RuleFinding> {
    let sinks = [Sink {
        kind: "database".into(),
        module: "db".into(),
        export: "query".into(),
    }];
    analyze_targets(directory, file, policy, &sinks)
}

fn analyze_targets(
    directory: &str,
    file: &str,
    policy: Unanalyzable,
    sinks: &[Sink],
) -> Vec<super::RuleFinding> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/query-reached-per-item")
        .join(directory);
    let source = std::fs::read_to_string(root.join(file)).unwrap();
    project(
        file,
        Some(&source),
        file.rsplit_once('.').unwrap().1,
        &ctx(sinks, policy),
    )
}

fn calls(file: &str) -> Vec<(String, bool)> {
    findings(file)
        .into_iter()
        .map(|finding| (finding.import.unwrap(), finding.target.is_some()))
        .collect()
}

#[test]
fn resolves_direct_import_and_skips_clean_helpers() {
    assert_eq!(calls("py/a.py"), [("query".into(), true)]);
    assert!(calls("web/web.go").is_empty());
}

#[test]
fn preserves_unknown_shadowed_and_io_calls() {
    assert_eq!(
        calls("py/control.py"),
        [
            ("lookup".into(), true),
            ("helper".into(), true),
            ("receiver.append".into(), false),
            ("str".into(), false),
            ("tags.add".into(), false),
            ("out.append".into(), false),
            ("lookup".into(), false),
        ]
    );
    assert_eq!(
        calls("web/control.go"),
        [
            "sql.Open",
            "http.Get",
            "other.TrimSpace",
            "append",
            "output.Sprint"
        ]
        .map(|name| (name.to_owned(), false))
    );
}

#[test]
fn language_builtins_snapshot() {
    let cases = ["py/a.py", "py/control.py", "web/web.go", "web/control.go"]
        .map(|file| (file, findings(file)));
    insta::assert_snapshot!(
        "language_builtins",
        serde_json::to_string_pretty(&cases).unwrap()
    );
}

#[test]
fn configured_standard_library_effect_still_wins() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/query-reached-per-item/language-builtins/web/control.go");
    let source = std::fs::read_to_string(path).unwrap();
    let sinks = [Sink {
        kind: "format".into(),
        module: "fmt".into(),
        export: "Errorf".into(),
    }];
    let found = project(
        "web/control.go",
        Some(&source),
        "go",
        &ctx(&sinks, Unanalyzable::Ignore),
    );
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].import.as_deref(), Some("output.Errorf"));
}

#[test]
fn class_members_and_deferred_calls_do_not_prove_imported_effects() {
    let findings = analyze_fixture("python-scopes", "py/scopes.py");
    let rows: Vec<_> = findings
        .iter()
        .map(|f| (f.line, f.import.as_deref().unwrap(), f.target.is_some()))
        .collect();
    assert_eq!(
        rows,
        [
            (7, "query", false),
            (11, "query", true),
            (21, "fetch", false),
            (22, "fetch", true),
            (23, "wrap", false),
            (23, "fetch", false),
            (38, "stream", false),
            (39, "iterate", false),
            (40, "query", true),
            (42, "query", true),
            (48, "<callback>", false),
            (49, "<callback>", false),
            (50, "<callback>", false),
            (51, "exec", false),
            (52, "eval", false),
            (56, "<callback>", false),
            (57, "query", false),
            (60, "next", false),
            (61, "query", true),
            (67, "<callback>", false),
            (77, "query", true),
            (78, "query", true),
            (79, "query", true),
            (80, "query", true),
            (84, "<callback>", false),
            (85, "<callback>", false),
        ]
    );
    insta::assert_snapshot!(
        "python_scopes",
        serde_json::to_string_pretty(&findings).unwrap()
    );
}

#[test]
fn go_shadowing_is_package_scoped() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/query-reached-per-item/go-package/web");
    let files: Vec<_> = ["read.go", "other.go", "read_test.go", "external_test.go"]
        .into_iter()
        .map(|name| {
            (
                name.to_owned(),
                Some(std::fs::read_to_string(root.join(name)).unwrap().into()),
                name != "other.go",
            )
        })
        .collect();
    let sinks = [Sink {
        kind: "database".into(),
        module: "store".into(),
        export: "Query".into(),
    }];
    let findings = super::super::project_go_directory(&files, &ctx(&sinks, Unanalyzable::Advise));
    assert_eq!(
        findings
            .iter()
            .map(|f| (f.import.as_deref().unwrap(), f.target.is_some()))
            .collect::<Vec<_>>(),
        [
            ("len", false),
            ("cap", false),
            ("sort.Slice", false),
            ("json.Marshal", false),
            ("sort.Sort", false),
            ("sort.Stable", false),
            ("sort.IsSorted", false),
            ("heap.Init", false),
            ("slices.Collect", false),
            ("maps.Collect", false),
            ("strings.ContainsFunc", false),
            ("bytes.ContainsFunc", false),
            ("rand.Shuffle", false),
            ("r2.Shuffle", false),
            ("<callback>", false),
            ("<callback>", false),
            ("<callback>", false),
            ("<callback>", false),
            ("<callback>", false),
            ("<callback>", false),
            ("<callback>", false),
            ("<callback>", false),
            ("<callback>", false)
        ]
    );
    insta::assert_snapshot!(
        "go_package",
        serde_json::to_string_pretty(&findings).unwrap()
    );
}

#[test]
fn nested_writes_and_generator_callbacks_cannot_prove_queries() {
    let findings = analyze_fixture("python-scopes", "py/rebinding.py");
    let rows: Vec<_> = findings
        .iter()
        .map(|f| (f.line, f.import.as_deref().unwrap(), f.target.is_some()))
        .collect();
    assert_eq!(
        rows,
        [
            (19, "query", false),
            (20, "kept", true),
            (32, "lookup", false),
            (36, "<callback>", false),
            (37, "kept", true),
            (41, "kept", false),
            (43, "kept", true),
            (49, "kept", false),
            (56, "kept", false),
            (60, "abs", false),
            (61, "<callback>", false),
            (64, "abs", true),
            (65, "abs", true),
        ]
    );
    insta::assert_snapshot!(
        "python_rebinding",
        serde_json::to_string_pretty(&findings).unwrap()
    );
}

#[test]
fn directly_consumed_generators_preserve_query_proofs() {
    let findings = analyze_fixture("python-scopes", "py/consumers.py");
    let probes: Vec<_> = findings
        .iter()
        .map(|f| (f.line, f.import.as_deref(), f.target.is_some()))
        .collect();
    assert_eq!(
        probes,
        [
            (5, Some("db.query"), true),
            (7, Some("db.query"), true),
            (8, Some("db.query"), true),
            (9, Some("db.query"), true),
            (10, Some("db.query"), true),
            (12, Some("db.query"), true),
            (14, Some("db.query"), true),
            (15, Some("db.query"), true),
            (20, Some("db.query"), true),
            (24, Some("<callback>"), false),
            (25, Some("<callback>"), false),
            (26, Some("<callback>"), false),
            (30, Some("<callback>"), false),
            (34, Some("db.query"), true),
            (35, Some("db.query"), true),
            (40, Some("<callback>"), false),
        ]
    );
    let enforced = analyze_with_policy("python-scopes", "py/consumers.py", Unanalyzable::Ignore);
    assert_eq!(
        enforced
            .iter()
            .map(|finding| finding.line)
            .collect::<Vec<_>>(),
        [5, 7, 8, 9, 10, 12, 14, 15, 20, 34, 35]
    );
    insta::assert_snapshot!(
        "consumed_generators",
        serde_json::to_string_pretty(&findings).unwrap()
    );
}

#[test]
fn go_methods_and_unreadable_siblings_have_distinct_scopes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/query-reached-per-item/go-package/methods");
    let source = std::fs::read_to_string(root.join("read.go")).unwrap();
    let mut files = vec![("read.go".to_owned(), Some(source.into()), true)];
    let ctx = ctx(&[], Unanalyzable::Advise);
    let project = super::super::project_go_directory;
    let clean = project(&files, &ctx);
    assert!(clean.is_empty(), "{clean:#?}");
    files.push(("missing_test.go".to_owned(), None, false));
    assert!(project(&files, &ctx).is_empty());
    files.push(("missing.go".to_owned(), None, false));
    let findings = project(&files, &ctx);
    assert_eq!(
        findings
            .iter()
            .map(|f| f.import.as_deref())
            .collect::<Vec<_>>(),
        [Some("append"), Some("len")]
    );
    insta::assert_snapshot!(
        "unreadable_sibling",
        serde_json::to_string_pretty(&findings).unwrap()
    );
}

#[test]
fn python_named_imports_match_only_the_declaring_module() {
    let file = "py/submodule.py";
    let findings = analyze_fixture("python-scopes", file);
    assert_eq!(
        findings
            .iter()
            .map(|f| (f.line, f.import.as_deref(), f.target.is_some()))
            .collect::<Vec<_>>(),
        [
            (13, Some("fetch"), false),
            (14, Some("load"), false),
            (15, Some("helper"), false),
            (17, Some("fetch"), false),
        ]
    );
    insta::assert_snapshot!(
        "submodule_imports",
        serde_json::to_string_pretty(&findings).unwrap()
    );
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/query-reached-per-item/python-scopes");
    let source = std::fs::read_to_string(root.join(file)).unwrap();
    let sinks = ["db", "db.helpers"].map(|module| Sink {
        kind: "database".into(),
        module: module.into(),
        export: if module == "db" { "query" } else { "fetch" }.into(),
    });
    let exact = project(
        file,
        Some(&source),
        "py",
        &ctx(&sinks, Unanalyzable::Advise),
    );
    assert_eq!(
        exact
            .iter()
            .map(|f| (f.line, f.target.is_some()))
            .collect::<Vec<_>>(),
        [(13, true), (14, true), (15, true), (17, true)]
    );
    insta::assert_snapshot!(
        "submodule_imports_exact",
        serde_json::to_string_pretty(&exact).unwrap()
    );
}

#[test]
fn rare_callbacks_distinguish_execution_from_uncertainty() {
    let directory = "rare-callbacks";
    let python = analyze_fixture(directory, "py/cases.py");
    let sinks = [("store", "Query"), ("f", "Sprintf")].map(|(module, export)| Sink {
        kind: "database".into(),
        module: module.into(),
        export: export.into(),
    });
    let go = analyze_targets(directory, "web/cases.go", Unanalyzable::Advise, &sinks);
    assert_eq!(
        python
            .iter()
            .map(|f| (f.line, f.target.is_some()))
            .collect::<Vec<_>>(),
        [
            (14, false),
            (16, false),
            (17, true),
            (18, true),
            (22, false),
            (23, false)
        ]
    );
    assert_eq!(
        go.iter()
            .map(|f| (f.line, f.import.as_deref().unwrap()))
            .collect::<Vec<_>>(),
        [
            (16, "regexp.MatchReader"),
            (19, "sort.Slice"),
            (19, "<callback>"),
            (22, "<callback>"),
            (34, "<callback>"),
            (41, "<callback>"),
        ]
    );
    insta::assert_snapshot!(
        "rare_callbacks",
        serde_json::to_string_pretty(&(python, go)).unwrap()
    );
}
