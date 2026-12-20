use super::super::check_json_snapshot::assert_saved_fixture_report;
use super::rule;
#[path = "cli_rrb_callback_factory.rs"]
mod cli_rrb_callback_factory;
#[path = "cli_rrb_callback_proofs.rs"]
mod cli_rrb_callback_proofs;

#[test]
fn query_reached_per_item_language_call_policy() {
    let value = assert_saved_fixture_report(
        "query_reached_per_item_language_call_policy",
        &[rule(
            "languages",
            "query-reached-per-item/language-call-policy",
            "policy.yml",
        )],
        &[],
        &[],
    );
    let report = &value["languages"]["report"];
    let files = [
        "python/worker.py",
        "go/worker.go",
        "rust/worker.rs",
        "ruby/worker.rb",
        "php/worker.php",
        "java/Worker.java",
        "kotlin/Worker.kt",
        "elixir/worker.ex",
        "dart/worker.dart",
        "swift/Worker.swift",
        "csharp/Worker.cs",
    ];
    for file in files {
        assert!(
            report["rules"].as_array().is_some_and(|findings| {
                findings.iter().any(|finding| {
                    finding["file"] == file
                        && finding["message"].as_str().unwrap().contains("read_row")
                })
            }),
            "{file} proven finding missing: {report}"
        );
        assert!(
            report["advisories"].as_array().is_some_and(|findings| {
                findings.iter().any(|finding| {
                    finding["file"] == file && finding["causes"][0]["kind"] == "unresolved-dispatch"
                })
            }),
            "{file} unproven advisory missing: {report}"
        );
    }
    let rules = report["rules"].as_array().unwrap();
    let advisories = report["advisories"].as_array().unwrap();
    for (file, line) in [
        ("csharp/Interpolation.cs", 4),
        ("elixir/keyword_comprehension.ex", 3),
    ] {
        let rows: Vec<_> = rules
            .iter()
            .filter(|finding| finding["file"] == file)
            .collect();
        assert_eq!(rows.len(), 1, "{file}: {rows:?}");
        assert_eq!(rows[0]["line"], line, "{file}");
    }
    assert!(rules
        .iter()
        .all(|finding| finding["file"] != "python/recovered.py"));
    for (file, lines) in [
        ("go/callbacks.go", &[5][..]),
        ("ruby/callbacks.rb", &[2]),
        ("elixir/enum_callbacks.ex", &[3, 4, 5, 6, 7, 9]),
        ("elixir/enum_predicate_arity.ex", &[13, 14]),
        ("php/callbacks.php", &[3]),
        ("java/Callbacks.java", &[3]),
        ("kotlin/Callbacks.kt", &[2]),
        ("swift/Callbacks.swift", &[2]),
        ("dart/callbacks.dart", &[2]),
        ("csharp/Callbacks.cs", &[3]),
        ("rust/callbacks.rs", &[2, 6]),
        ("kotlin/Defaults.kt", &[7]),
        ("ruby/defaults.rb", &[7]),
        ("swift/Defaults.swift", &[7]),
        ("python/defaults.py", &[10]),
        ("go/shadow_evidence.go", &[23]),
        ("elixir/defaults.ex", &[6]),
        ("php/namespaced_calls.php", &[4]),
        ("python/callbacks.py", &[4, 6]),
        ("python/helper_bindings.py", &[27, 33]),
    ] {
        let mut actual: Vec<_> = rules
            .iter()
            .filter(|finding| finding["file"] == file)
            .map(|finding| finding["line"].as_u64().unwrap())
            .collect();
        actual.sort_unstable();
        assert_eq!(actual, lines, "{file}");
    }
    let mut macros: Vec<_> = advisories
        .iter()
        .filter(|finding| finding["file"] == "rust/macros.rs")
        .map(|finding| {
            (
                finding["line"].as_u64().unwrap(),
                finding["import"].as_str().unwrap(),
                finding["causes"][0]["kind"].as_str().unwrap(),
            )
        })
        .collect();
    macros.sort_unstable();
    assert_eq!(
        macros,
        [
            (3, "<macro>.vec", "unresolved-dispatch"),
            (4, "<macro>.report", "unresolved-dispatch")
        ]
    );
    assert!(rules
        .iter()
        .all(|finding| finding["file"] != "rust/macros.rs"));
    for (file, expected) in [
        (
            "rust/opaque_callbacks.rs",
            &[(2, "<callback>"), (3, "<callback>"), (5, "<expr>")][..],
        ),
        (
            "ruby/opaque_callbacks.rb",
            &[(2, "<callback>"), (4, "<expr>")],
        ),
        (
            "elixir/opaque_callbacks.ex",
            &[(3, "<callback>"), (4, "<callback>")],
        ),
        (
            "php/opaque_callbacks.php",
            &[(3, "<callback>"), (5, "<expr>"), (5, "selector")],
        ),
    ] {
        let mut actual: Vec<_> = advisories
            .iter()
            .filter(|finding| finding["file"] == file)
            .map(|finding| {
                assert_eq!(finding["causes"][0]["kind"], "unresolved-dispatch");
                (
                    finding["line"].as_u64().unwrap(),
                    finding["import"].as_str().unwrap(),
                )
            })
            .collect();
        actual.sort_unstable();
        assert_eq!(actual, expected, "{file}");
        assert!(
            rules.iter().all(|finding| finding["file"] != file),
            "{file}"
        );
    }
    for (file, expected) in [
        ("python/callbacks.py", &[5, 7, 8][..]),
        ("elixir/enum_callbacks.ex", &[12]),
        ("elixir/enum_predicate_arity.ex", &[9, 10, 15]),
        ("python/helper_bindings.py", &[7, 19, 20, 31]),
        ("ruby/unknown_iterator.rb", &[2, 3]),
        ("rust/unknown_iterator.rs", &[4, 5]),
        ("rust/helper_bindings.rs", &[6, 20]),
        ("go/shadow_evidence.go", &[11, 19, 30]),
        ("ruby/bare_identifiers.rb", &[4, 10, 18]),
    ] {
        let mut lines: Vec<_> = advisories
            .iter()
            .filter(|finding| finding["file"] == file)
            .map(|finding| {
                assert_eq!(finding["causes"][0]["kind"], "unresolved-dispatch");
                finding["line"].as_u64().unwrap()
            })
            .collect();
        lines.sort_unstable();
        assert_eq!(lines, expected, "{file}");
    }
    assert!(advisories
        .iter()
        .all(|finding| finding["file"] != "rust/callbacks.rs"));
    assert!(rules
        .iter()
        .all(|finding| finding["file"] != "ruby/bare_identifiers.rb"));
    let recovered: Vec<_> = advisories
        .iter()
        .filter(|finding| finding["file"] == "python/recovered.py")
        .collect();
    assert_eq!(recovered.len(), 1, "{recovered:?}");
    assert_eq!(recovered[0]["line"], 1);
    assert_eq!(recovered[0]["causes"][0]["kind"], "unresolved-dispatch");
}

#[test]
fn query_reached_per_item_receiver_dispatch() {
    let reports = assert_saved_fixture_report(
        "query_reached_per_item_receiver_dispatch",
        &[
            rule(
                "alone",
                "query-reached-per-item/receiver-parity",
                "alone.yml",
            ),
            rule(
                "together",
                "query-reached-per-item/receiver-parity",
                "together.yml",
            ),
            rule(
                "followups",
                "query-reached-per-item/receiver-followups",
                ".no-mistakes.yml",
            ),
            rule(
                "paths",
                "query-reached-per-item/receiver-paths",
                ".no-mistakes.yml",
            ),
            rule(
                "dispatch",
                "query-reached-per-item/receiver-dispatch",
                ".no-mistakes.yml",
            ),
            rule(
                "binding_defaults",
                "query-reached-per-item/binding-defaults",
                ".no-mistakes.yml",
            ),
            rule(
                "defaults",
                "query-reached-per-item/receiver-defaults",
                ".no-mistakes.yml",
            ),
            rule(
                "controls",
                "query-reached-per-item/receiver-dispatch-controls",
                ".no-mistakes.yml",
            ),
            rule(
                "tie_breaking",
                "query-reached-per-item/receiver-tie-breaking",
                ".no-mistakes.yml",
            ),
        ],
        &[],
        &[],
    );
    let followups = reports["followups"]["report"]["rules"].as_array().unwrap();
    let mut hits: Vec<_> = followups
        .iter()
        .map(|finding| {
            (
                finding["file"].as_str().unwrap(),
                finding["line"].as_u64().unwrap(),
            )
        })
        .collect();
    hits.sort_unstable();
    assert_eq!(
        hits,
        [
            ("callback.mts", 9),
            ("callback.mts", 10),
            ("delegation.mts", 4),
            ("delegation.mts", 5),
            ("delegation.mts", 6),
            ("module.mts", 4),
            ("public.mts", 4),
            ("static.mts", 9),
            ("static.mts", 11),
        ]
    );
    let paths = reports["paths"]["report"]["rules"].as_array().unwrap();
    assert_eq!(paths.len(), 2);
    assert!(paths.iter().all(|rule| rule["file"] == "paths.mts"));
    let forbidden = |key: &str| {
        reports[key]["report"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|rule| rule["rule"] == "forbidden-calls")
            .collect::<Vec<_>>()
    };
    let alone = forbidden("alone");
    assert_eq!(alone, forbidden("together"));
    assert_eq!(
        alone
            .iter()
            .filter(|rule| rule["target"] == "repository function `reader.ts#Reader/load`")
            .count(),
        2
    );
    let controls = reports["controls"]["report"]["rules"].as_array().unwrap();
    assert!(!controls.iter().any(|rule| rule["file"] == "callback.mts"));
    assert!(!controls.iter().any(|rule| rule["file"] == "reference.mts"));
    for (file, expected) in [
        ("iteration-owners.mts", vec![11]),
        ("custom-iterator.mts", vec![]),
        ("property-reads.mts", vec![]),
        ("accessor-directions.mts", vec![5, 6]),
        ("iteration-alias.mts", vec![8, 13]),
        ("iteration-scope.js", vec![5]),
        ("inline-arrays.mts", vec![3, 4, 6, 8]),
        ("updates.mts", vec![3, 4, 5]),
        ("tuple-calls.mts", vec![7, 8, 9, 11]),
        ("runtime-keys.mts", vec![4, 5, 6, 7, 8]),
    ] {
        let mut lines = controls
            .iter()
            .filter(|rule| rule["file"] == file)
            .map(|rule| rule["line"].as_u64().unwrap())
            .collect::<Vec<_>>();
        lines.sort_unstable();
        assert_eq!(lines, expected, "{file}");
    }
    let mut entries = controls
        .iter()
        .filter(|rule| rule["file"] == "exclusive-entry.mts")
        .map(|rule| rule["line"].as_u64().unwrap())
        .collect::<Vec<_>>();
    entries.sort_unstable();
    assert_eq!(entries, [4, 25]);
    let delegated = controls
        .iter()
        .filter(|rule| rule["file"] == "exclusive-delegation.mts")
        .collect::<Vec<_>>();
    assert_eq!(delegated.len(), 1);
    assert!(delegated[0]["target"]
        .as_str()
        .unwrap()
        .contains("Forward/read"));
    assert_eq!(
        controls
            .iter()
            .filter(|rule| rule["file"] == "hidden.mts")
            .count(),
        3
    );
    let findings = reports["dispatch"]["report"]["rules"].as_array().unwrap();
    let files = findings
        .iter()
        .map(|finding| finding["file"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(files, ["delegated.mts", "plain.mts"]);
    assert!(findings[0]["target"]
        .as_str()
        .unwrap()
        .contains("Child/read"));
    let mut tie_targets: Vec<_> = reports["tie_breaking"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| {
            (
                finding["line"].as_u64().unwrap(),
                finding["target"].as_str().unwrap(),
                finding["message"]
                    .as_str()
                    .unwrap()
                    .contains("transaction client only"),
            )
        })
        .collect();
    tie_targets.sort_unstable();
    assert_eq!(
        tie_targets,
        [
            (
                6,
                "storage: EqualHopBase/run → EqualHopBase/read → write",
                false
            ),
            (
                12,
                "storage: LongerLocalBase/run → AaaShorterSub/read → write",
                false
            ),
            (
                17,
                "storage: TxLocalBase/run → AaaNonTxSub/read → write",
                false
            ),
            (
                22,
                "storage: QuietBase/run → AaaOnlySinkSub/read → write",
                false
            ),
        ]
    );
}

#[test]
fn query_reached_per_item_language_scope() {
    assert_saved_fixture_report(
        "query_reached_per_item_language_scope",
        &[rule(
            "scope",
            "query-reached-per-item/language-scope",
            "policy.yml",
        )],
        &[],
        &[],
    );
}

#[test]
fn query_reached_per_item_rust_await_transparent_blocks() {
    assert_saved_fixture_report(
        "query_reached_per_item_rust_await_transparent_blocks",
        &[rule(
            "transparent",
            "query-reached-per-item/rust-await-blocks/transparent",
            "../policy.yml",
        )],
        &[],
        &[],
    );
}

#[test]
fn query_reached_per_item_rust_await_opaque_blocks() {
    assert_saved_fixture_report(
        "query_reached_per_item_rust_await_opaque_blocks",
        &[rule(
            "opaque",
            "query-reached-per-item/rust-await-blocks/opaque",
            "../policy.yml",
        )],
        &[],
        &[],
    );
}

#[test]
fn queue_single_flight_check_json_snapshot() {
    let mut rules: Vec<_> = [
        "different",
        "fallthrough",
        "default",
        "queues",
        "outer-break",
        "local-break",
        "nested-break",
        "loop-outer-break",
        "loop-local-break",
        "loop-do-continue",
        "key-reassigned",
        "key-param-shadow",
        "key-template-shadow",
        "key-binding",
        "shared",
        "module-same",
        "module-distinct",
        "module-reexport",
        "module-reexport-alias",
        "module-reexport-alias-counter",
        "module-reexport-counter",
        "module-reexport-default",
        "module-reexport-default-counter",
        "module-reexport-unresolved",
        "module-reexport-unresolved-counter",
        "module-reexport-variable",
        "module-reexport-variable-counter",
        "dynamic-disjoint",
        "dynamic-alias",
        "dynamic-ambiguous",
        "bullmq-counter",
        "cross-library-bullmq-counter",
        "cross-library-factory",
        "cross-library-glide",
    ]
    .into_iter()
    .map(|name| {
        rule(
            name,
            &format!("queue-single-flight/{name}"),
            ".no-mistakes.yml",
        )
    })
    .collect();
    rules.push(rule(
        "disabled",
        "queue-single-flight/different",
        "../disabled.yml",
    ));
    super::super::check_json_snapshot::assert_saved_fixture("queue_single_flight", &rules);
}
