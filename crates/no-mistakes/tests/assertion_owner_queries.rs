use super::*;
use std::path::Path;

fn forwarded_fixture() -> PathBuf {
    crate::check_json_snapshot::rules_path(
        "coverage-producer-assertion-owner-forwarded",
        "fixture",
        "",
    )
}

fn dependency_report(root: &Path, producer: &str, relationships: &[&str]) -> serde_json::Value {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["dependencies", producer])
        .args(
            relationships
                .iter()
                .flat_map(|&relationship| ["--relationship", relationship]),
        )
        .args(["--symbols", "--format", "json", "--root"])
        .arg(root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn assertion_owner_queries_do_not_follow_another_callers_callback() {
    let root = forwarded_fixture();
    for (producer, reaches_scenario) in [
        ("runner.mts#forwarded", true),
        ("boundaries.mts#unownedArgument", false),
        ("boundaries.mts#boundAndUnsupplied", true),
        ("boundaries.mts#partialBoundCallback", false),
    ] {
        let report = dependency_report(&root, producer, &["call", "assertion-owner"]);
        let files = report["files"].as_array().unwrap();
        assert_eq!(
            files
                .iter()
                .any(|node| node["file"] == "scenario.mts" && node["symbol"] == "scenario"),
            reaches_scenario,
            "{report}"
        );
        if !reaches_scenario {
            assert!(
                files.iter().any(|node| node["symbol"] == "runStep"),
                "{report}"
            );
        }
    }
    for (producer, callback) in [
        ("runner.mts#forwarded", "scenario"),
        ("boundaries.mts#unownedArgument", "unowned"),
    ] {
        let report = dependency_report(&root, producer, &["call", "assertion-owner"]);
        assert!(
            report["files"].as_array().unwrap().iter().any(|node| {
                node["symbol"] == callback
                    && node["depth"] == 1
                    && node["via"] == serde_json::json!(["assertion-owner"])
            }),
            "{report}"
        );
    }
}

#[test]
fn assertion_owner_mixed_queries_only_credit_executed_dispatch() {
    let root = forwarded_fixture();
    for (producer, proves_owner) in [
        ("liveBuiltinDispatch", true),
        ("deadBuiltinDispatch", false),
        ("discardedGeneratorDispatch", false),
        ("skipDispatchInitializer", false),
        ("inheritedConstructor", true),
    ] {
        let report = dependency_report(
            &root,
            &format!("final-review.mts#{producer}"),
            &["call", "assertion-owner"],
        );
        assert_eq!(
            report["files"].as_array().unwrap().iter().any(|node| {
                node["symbol"] == "verify"
                    && node["via"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|kind| kind == "assertion-owner")
            }),
            proves_owner,
            "{report}"
        );
    }
}

#[test]
fn assertion_owner_storage_callback_proof_belongs_to_the_supplying_invocation() {
    let root = crate::check_json_snapshot::rules_path(
        "coverage-producer-assertion-owner-builtins",
        "fixture",
        "",
    );
    for (producer, proves_owner) in [("forwardedRun", true), ("invokeRun", false)] {
        let report = dependency_report(
            &root,
            &format!("src/storage-forwarded.mts#{producer}"),
            &["assertion-owner"],
        );
        assert_eq!(
            report["files"]
                .as_array()
                .unwrap()
                .iter()
                .any(|node| { node["symbol"] == "owner" && node["depth"] == 1 }),
            proves_owner,
            "{report}"
        );
    }
}

#[test]
fn assertion_owner_queries_require_an_executed_callback() {
    let root = forwarded_fixture();
    let report = dependency_report(
        &root,
        "boundaries.mts#unreachableTable",
        &["assertion-owner"],
    );
    let files = report["files"].as_array().unwrap();
    assert!(
        files
            .iter()
            .any(|node| node["symbol"] == "unreachableRunner"),
        "{report}"
    );
    assert!(
        files.iter().all(|node| node["symbol"] != "scenario"),
        "{report}"
    );
    for producer in [
        "boundaries.mts#unreachableEntry",
        "boundaries.mts#dormantTable",
    ] {
        let report = dependency_report(&root, producer, &["assertion-owner"]);
        assert_eq!(report["files"], serde_json::json!([]), "{report}");
    }
}

#[test]
fn assertion_owner_queries_do_not_credit_conditional_parameter_initializers() {
    let root = forwarded_fixture();
    for producer in [
        "explicitInitializerOverride",
        "explicitRestInitializerOverride",
        "explicitComputedInitializerOverride",
        "uninvokedComputedDefault",
    ] {
        let producer = format!("boundaries.mts#{producer}");
        let report = dependency_report(&root, &producer, &["assertion-owner"]);
        assert_eq!(report["files"], serde_json::json!([]), "{report}");
    }
    let report = dependency_report(
        &root,
        "boundaries.mts#evaluatedComputedKey",
        &["assertion-owner"],
    );
    assert!(
        report["files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|node| node["symbol"] == "computedKeyProof"),
        "{report}"
    );
}

#[test]
fn assertion_owner_queries_use_the_active_default_and_skip_generator_bodies() {
    let root = forwarded_fixture();
    for (producer, expected) in [
        ("omittedGenerator", true),
        ("undefinedGenerator", true),
        ("suppliedGenerator", false),
        ("unknownGenerator", false),
        ("nestedArgument", true),
        ("conditionalArm", false),
        ("chainedOverride", false),
        ("chainedOmission", true),
        ("boundFactory", true),
        ("boundOmitted", true),
        ("dispatchedNull", false),
        ("dispatchedUndefined", true),
        ("dispatchedSpread", false),
        ("boundUndefined", true),
        ("boundSkipped", false),
        ("boundUncertain", false),
    ] {
        let producer = format!("review-regressions.mts#{producer}");
        let report = dependency_report(&root, &producer, &["assertion-owner"]);
        let files = report["files"].as_array().unwrap();
        assert_eq!(
            files.iter().any(|node| node["symbol"] == "verify"),
            expected,
            "{report}"
        );
    }
    let report = dependency_report(
        &root,
        "boundaries.mts#omittedInitializer",
        &["assertion-owner"],
    );
    assert_eq!(report["files"][0]["symbol"], "scenario", "{report}");
}

#[test]
fn assertion_owner_mixed_queries_stop_at_discarded_generators() {
    let root = forwarded_fixture();
    for (producer, reaches_verify) in [("discardedGenerator", false), ("executedCallback", true)] {
        let report = dependency_report(
            &root,
            &format!("review-regressions.mts#{producer}"),
            &["call", "assertion-owner"],
        );
        let files = report["files"].as_array().unwrap();
        assert!(
            files.iter().any(|node| node["symbol"] == "invoke"),
            "{report}"
        );
        assert_eq!(
            files.iter().any(|node| node["symbol"] == "verify"),
            reaches_verify,
            "{report}"
        );
    }
}

#[test]
fn assertion_owner_queries_only_publish_resolved_table_members() {
    let root = forwarded_fixture();
    let unresolved = dependency_report(
        &root,
        "review-table-proofs.mts#partiallyResolvedMember",
        &["assertion-owner"],
    );
    assert_eq!(unresolved["files"], serde_json::json!([]), "{unresolved}");

    let mixed = dependency_report(
        &root,
        "review-table-proofs.mts#partiallyResolvedWithUnownedMember",
        &["assertion-owner"],
    );
    let files = mixed["files"].as_array().unwrap();
    assert_eq!(files.len(), 1, "{mixed}");
    assert_eq!(files[0]["symbol"], "noop", "{mixed}");
    assert_eq!(files[0]["depth"], 1, "{mixed}");
}

#[test]
fn assertion_owner_queries_preserve_unknown_factory_bindings() {
    let root = forwarded_fixture();
    for producer in ["localFactory", "importedFactory", "wrappedFactory"] {
        let report = dependency_report(
            &root,
            &format!("factory-bound-entry.mts#{producer}"),
            &["call", "assertion-owner"],
        );
        let files = report["files"].as_array().unwrap();
        assert!(
            files.iter().any(|node| node["symbol"] == "invoke"),
            "{report}"
        );
        assert!(
            files.iter().all(|node| node["symbol"] != "verify"),
            "{report}"
        );
    }
    let report = dependency_report(
        &root,
        "factory-bound-entry.mts#namespaceCallback",
        &["call", "assertion-owner"],
    );
    assert!(
        report["files"].as_array().unwrap().iter().any(|node| {
            node["symbol"] == "verify" && node["via"] == serde_json::json!(["assertion-owner"])
        }),
        "{report}"
    );
}

#[test]
fn assertion_owner_review_regressions_check_json_snapshot() {
    let root = forwarded_fixture();
    let failure = root.with_file_name("source-failure");
    let setup = |name: &'static str| (name, failure.clone(), failure.join(format!("{name}.yml")));
    let callback = root.with_file_name("callback");
    crate::check_json_snapshot::assert_saved_fixture_checked(
        "coverage_producer_assertion_owner_review_regressions",
        &[
            (
                "review-regressions",
                root.clone(),
                root.join("review-regressions.yml"),
            ),
            (
                "spread-accessor-proto",
                root.clone(),
                root.join("spread-accessor-proto.yml"),
            ),
            (
                "callback-defaults",
                root.clone(),
                root.join("callback-defaults.yml"),
            ),
            (
                "executed",
                callback.clone(),
                callback.join("no-mistakes.yml"),
            ),
            ("nested", callback.clone(), callback.join("nested.yml")),
            (
                "generator",
                callback.clone(),
                callback.join("generator.yml"),
            ),
            (
                "non-callable",
                callback.clone(),
                callback.join("non-callable.yml"),
            ),
            (
                "conditional",
                callback.clone(),
                callback.join("conditional.yml"),
            ),
            ("factory", callback.clone(), callback.join("factory.yml")),
            ("relayed", callback.clone(), callback.join("relayed.yml")),
            (
                "indirect-table-failure",
                callback.clone(),
                callback.join("indirect-table-failure.yml"),
            ),
            (
                "unused-relay",
                callback.clone(),
                callback.join("unusedRelayInput.yml"),
            ),
            ("object", callback.clone(), callback.join("object.yml")),
            ("stored", callback.clone(), callback.join("stored.yml")),
            ("selected", callback.clone(), callback.join("selected.yml")),
            ("shadowed", callback.clone(), callback.join("shadowed.yml")),
            ("unused", callback.clone(), callback.join("unused.yml")),
            ("slots", callback.clone(), callback.join("slots.yml")),
            setup("forwardedUnknown"),
            setup("forwardedOmitted"),
            setup("forwardedSupplied"),
            setup("boundNumeric"),
            setup("boundUndefined"),
            setup("directNumeric"),
            setup("initializer-supplied"),
            setup("initializer-omitted"),
            setup("initializer-explicitUndefined"),
            setup("initializer-unknown"),
            setup("initializer-source-failure"),
            (
                "review-table-proofs",
                root.clone(),
                root.join("review-table-proofs.yml"),
            ),
        ],
        &[],
        false,
        &[],
        &mut |document| {
            for case in [
                "boundNumeric",
                "directNumeric",
                "forwardedSupplied",
                "initializer-supplied",
            ] {
                assert_eq!(document[case]["exitCode"], 0);
            }
            for case in [
                "initializer-source-failure",
                "initializer-omitted",
                "initializer-explicitUndefined",
                "initializer-unknown",
                "boundUndefined",
                "forwardedUnknown",
                "forwardedOmitted",
                "executed",
                "relayed",
                "selected",
                "stored",
                "nested",
            ] {
                let message = &mut document[case]["report"]["incomplete"][0]["message"];
                let (prefix, detail) = message.as_str().unwrap().split_once(": ").unwrap();
                assert!(!detail.is_empty());
                *message = serde_json::Value::String(prefix.to_owned());
            }
        },
    );
}

#[test]
fn assertion_owner_final_review_check_json_snapshot() {
    let root = forwarded_fixture();
    crate::check_json_snapshot::assert_saved_fixture_checked(
        "coverage_producer_assertion_owner_final_review",
        &[
            (
                "projected-table-cutoff",
                root.clone(),
                root.join("projected-table-cutoff.yml"),
            ),
            (
                "loop-getter-targets",
                root.clone(),
                root.join("loop-getter-targets.yml"),
            ),
            (
                "factory-bound",
                root.clone(),
                root.join("factory-bound.yml"),
            ),
            (
                "distinct-callback-budget",
                root.clone(),
                root.join("distinct-callback-budget.yml"),
            ),
            (
                "distinct-callback-pass",
                root.clone(),
                root.join("distinct-callback-pass.yml"),
            ),
            (
                "unowned-argument",
                root.clone(),
                root.join("unowned-argument.yml"),
            ),
        ],
        &[],
        false,
        &[],
        &mut |_| {},
    );
}

#[test]
fn table_contract_edges_belong_only_to_the_caller_supplying_the_import() {
    let root = forwarded_fixture();
    for (producer, expected) in [
        ("throughTable", true),
        ("mixedTable", true),
        ("unmatchedTable", false),
        ("modeledDispatch", false),
    ] {
        let report =
            dependency_report(&root, &format!("jobs.mts#{producer}"), &["assertion-owner"]);
        assert_eq!(
            report["files"]
                .as_array()
                .unwrap()
                .iter()
                .any(|node| { node["symbol"] == "contractOwner" && node["depth"] == 1 }),
            expected,
            "{report}"
        );
    }
}

#[test]
fn indirect_chain_preserves_normal_call_graph() {
    let root = forwarded_fixture();
    let leaf = dependency_report(&root, "indirect-chain.mts#leaf", &["call"]);
    assert_eq!(leaf["files"], serde_json::json!([]), "{leaf}");
    let report = dependency_report(&root, "indirect-chain.mts#firstCaller", &["call"]);
    let symbols: Vec<_> = report["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|node| node["symbol"].as_str())
        .collect();
    assert!(
        symbols.contains(&"wrapper") && symbols.contains(&"leaf"),
        "{report}"
    );
    assert!(
        !symbols.contains(&"second") && !symbols.contains(&"noOwner"),
        "{report}"
    );
}

#[path = "assertion_owner_duplicate_contracts.rs"]
mod assertion_owner_duplicate_contracts;
