use super::check_json_batch::assert_saved_fixture_batched_report;
use super::check_json_snapshot::rules_path;

pub(super) const RULE: &str = no_mistakes::codebase::rules::postgres_sql_statement_policy::RULE_ID;

#[test]
fn postgres_sql_statement_policy_scenario_manifests() {
    assert_eq!(RULE, "postgres-sql-statement-policy");
    let root = rules_path(RULE, "fixture", "scenario-manifest");
    let cases = [
        "scan-assigned",
        "scan-default-row",
        "scan-default-object",
        "scan-default-keyed",
        "scan-default-nested",
        "scan-default-fallback-escape",
        "scan-default-rest-row",
        "scan-default-read",
        "scan-rest-target-slot",
        "scan-rest-target",
        "scan-rest-slot",
        "scan-rest-row",
        "scan-target-read",
        "scan-nested-target",
        "scan-object-target",
        "scan-array-target",
        "scan-callback-alias",
        "scan-bound-row",
        "scan-selected",
        "scan-spread-index",
        "scan-spread-find",
        "scan-spread-bound",
        "scan-selected-copy",
        "scan-find-copy",
        "scan-double-copy",
        "scan-bound-read",
        "scan-assigned-slot",
        "scan-bound-projection",
        "scan-callback-read",
        "scan-alias-length",
        "scan-copy-length",
        "scan-alias-fields",
        "scan-copy-fields",
        "scan-project-call",
        "scan-project-new",
        "scan-project-reduce",
        "scan-project-held",
        "scan-project-fields",
        "scan-wrapper-fields",
        "scan-short-reattach",
        "scan-freeze",
        "scan-groups",
        "scan-flat",
        "scan-wrap",
        "scan-reduce-sequence",
        "scan-reduce-array",
        "scan-reduce-index",
        "scan-reduce-object",
        "scan-reduce-meta",
        "scan-reduce-scalar",
        "scan-reduce-or",
        "scan-reduce-and",
        "scan-reduce-nullish",
        "scan-nested",
        "scan-reduce-row",
        "scan-alias-push",
        "scan-slot",
        "scan-reattach",
        "scan-nested-spread",
        "scan-return-assignment",
        "scan-includes",
        "scan-field",
        "scan-callback-field",
        "scan-scalar-elements",
        "scan-scalar-reads",
        "scan-length",
        "scan-element",
        "scan-fresh",
        "scan-identity",
        "scan-alias-read",
        "scan-alias",
        "scan-row",
        "scan-let",
        "scan-var",
        "scan-destructure",
        "scan-member",
        "scan-primitive",
        "scan-slice",
        "scan-rebound",
        "scan-reduce",
        "scan-deep",
        "scan-new",
        "scan-spread",
        "scan-pattern",
        "scan-default",
        "scan-rest",
        "scan-scalar",
        "known",
        "unknown",
        "missing",
        "union",
        "computed",
        "mutated",
        "spread",
        "default",
        "default-invalid",
        "spread-chain",
        "spread-chain-unknown",
        "derived",
        "derived-import",
        "derived-mutated",
        "derived-copy-mutated",
        "derived-callback-mutated",
        "derived-callback-read",
        "derived-impure",
        "inline-wrapped",
        "inline-bare",
        "inline-nested",
        "inline-impure",
        "spread-call",
        "spread-cycle",
        "spread-unresolved",
        "spread-let",
        "spread-nested",
        "spread-missing",
        "spread-local",
        "spread-number",
        "spread-push",
        "spread-computed-call",
        "spread-computed-dynamic",
        "spread-computed-at",
        "spread-wrapped-as",
        "spread-wrapped-nonnull",
        "spread-wrapped-parentheses",
        "spread-wrapped-satisfies",
        "spread-wrapped-read",
        "spread-wrapped-argument",
        "spread-wrapped-member-write",
        "spread-wrapped-member-read",
        "spread-wrapped-member-callee",
        "spread-wrapped-static-callee",
        "spread-wrapped-callee-read",
        "spread-assign",
        "spread-import-mutated",
        "spread-init",
        "spread-alias",
        "spread-diamond",
        "spread-shadow",
        "spread-escape",
        "spread-project",
        "spread-export-mutated",
        "spread-branch-mutated",
        "reexport",
        "bad-id",
        "broken",
        "missing-file",
        "unproven",
        "both",
        "shared",
    ];
    let reports = assert_saved_fixture_batched_report(
        "postgres_sql_statement_policy_scenario_manifests",
        &cases.map(|name| (name, root.clone(), root.join(format!("{name}.yml")))),
    );
    assert_eq!(reports["scan-array-target"]["exitCode"], 1);
    assert_eq!(reports["scan-default-row"]["exitCode"], 1);
    assert_eq!(reports["scan-default-object"]["exitCode"], 1);
    assert_eq!(reports["scan-default-keyed"]["exitCode"], 1);
    assert_eq!(reports["scan-default-nested"]["exitCode"], 1);
    assert_eq!(reports["scan-default-fallback-escape"]["exitCode"], 1);
    assert_eq!(reports["scan-default-rest-row"]["exitCode"], 1);
    assert_eq!(reports["scan-default-read"]["exitCode"], 0);
    assert_eq!(reports["scan-object-target"]["exitCode"], 1);
    assert_eq!(reports["scan-nested-target"]["exitCode"], 1);
    assert_eq!(reports["scan-target-read"]["exitCode"], 0);
    assert_eq!(reports["scan-rest-row"]["exitCode"], 1);
    assert_eq!(reports["scan-rest-slot"]["exitCode"], 0);
    assert_eq!(reports["scan-rest-target"]["exitCode"], 1);
    assert_eq!(reports["scan-rest-target-slot"]["exitCode"], 0);
    assert_eq!(reports["scan-assigned"]["exitCode"], 1);
    assert_eq!(reports["scan-callback-alias"]["exitCode"], 1);
    assert_eq!(reports["scan-bound-row"]["exitCode"], 1);
    assert_eq!(reports["scan-selected"]["exitCode"], 1);
    assert_eq!(reports["scan-spread-index"]["exitCode"], 1);
    assert_eq!(reports["scan-spread-find"]["exitCode"], 1);
    assert_eq!(reports["scan-spread-bound"]["exitCode"], 1);
    assert_eq!(reports["scan-selected-copy"]["exitCode"], 0);
    assert_eq!(reports["scan-find-copy"]["exitCode"], 1);
    assert_eq!(reports["scan-double-copy"]["exitCode"], 0);
    assert_eq!(reports["scan-bound-read"]["exitCode"], 0);
    assert_eq!(reports["scan-assigned-slot"]["exitCode"], 0);
    assert_eq!(reports["scan-bound-projection"]["exitCode"], 0);
    assert_eq!(reports["scan-callback-read"]["exitCode"], 0);
    assert_eq!(reports["scan-alias-length"]["exitCode"], 0);
    assert_eq!(reports["scan-copy-length"]["exitCode"], 0);
    assert_eq!(reports["scan-alias-fields"]["exitCode"], 0);
    assert_eq!(reports["scan-copy-fields"]["exitCode"], 0);
    assert_eq!(reports["scan-project-call"]["exitCode"], 1);
    assert_eq!(reports["scan-project-new"]["exitCode"], 1);
    assert_eq!(reports["scan-project-reduce"]["exitCode"], 1);
    assert_eq!(reports["scan-project-held"]["exitCode"], 1);
    assert_eq!(reports["scan-project-fields"]["exitCode"], 0);
    assert_eq!(reports["scan-wrapper-fields"]["exitCode"], 0);
    assert_eq!(reports["scan-short-reattach"]["exitCode"], 1);
    assert_eq!(reports["scan-freeze"]["exitCode"], 1);
    assert_eq!(reports["scan-groups"]["exitCode"], 1);
    assert_eq!(reports["scan-flat"]["exitCode"], 1);
    assert_eq!(reports["scan-wrap"]["exitCode"], 1);
    assert_eq!(reports["scan-reduce-sequence"]["exitCode"], 1);
    assert_eq!(reports["scan-reduce-array"]["exitCode"], 1);
    assert_eq!(reports["scan-reduce-index"]["exitCode"], 1);
    assert_eq!(reports["scan-reduce-object"]["exitCode"], 1);
    assert_eq!(reports["scan-reduce-meta"]["exitCode"], 1);
    assert_eq!(reports["scan-reduce-scalar"]["exitCode"], 0);
    assert_eq!(reports["scan-reduce-or"]["exitCode"], 1);
    assert_eq!(reports["scan-reduce-and"]["exitCode"], 1);
    assert_eq!(reports["scan-reduce-nullish"]["exitCode"], 1);
    assert_eq!(reports["scan-nested"]["exitCode"], 1);
    assert_eq!(reports["scan-reduce-row"]["exitCode"], 1);
    assert_eq!(reports["scan-alias-push"]["exitCode"], 1);
    assert_eq!(reports["scan-slot"]["exitCode"], 0);
    assert_eq!(reports["scan-reattach"]["exitCode"], 1);
    assert_eq!(reports["scan-nested-spread"]["exitCode"], 1);
    assert_eq!(reports["scan-return-assignment"]["exitCode"], 1);
    assert_eq!(reports["scan-includes"]["exitCode"], 0);
    assert_eq!(reports["scan-field"]["exitCode"], 0);
    assert_eq!(reports["scan-callback-field"]["exitCode"], 0);
    assert_eq!(reports["scan-scalar-elements"]["exitCode"], 0);
    assert_eq!(reports["scan-scalar-reads"]["exitCode"], 0);
    assert_eq!(reports["scan-length"]["exitCode"], 0);
    assert_eq!(reports["scan-element"]["exitCode"], 1);
    assert_eq!(reports["scan-fresh"]["exitCode"], 0);
    assert_eq!(reports["scan-identity"]["exitCode"], 1);
    assert_eq!(reports["scan-alias-read"]["exitCode"], 0);
    assert_eq!(reports["scan-alias"]["exitCode"], 1);
    assert_eq!(reports["scan-row"]["exitCode"], 1);
    assert_eq!(reports["scan-let"]["exitCode"], 1);
    assert_eq!(reports["scan-var"]["exitCode"], 1);
    assert_eq!(reports["scan-destructure"]["exitCode"], 1);
    assert_eq!(reports["scan-member"]["exitCode"], 1);
    assert_eq!(reports["scan-primitive"]["exitCode"], 0);
    assert_eq!(reports["scan-slice"]["exitCode"], 0);
    assert_eq!(reports["scan-rebound"]["exitCode"], 0);
    assert_eq!(reports["scan-reduce"]["exitCode"], 0);
    assert_eq!(reports["scan-deep"]["exitCode"], 1);
    assert_eq!(reports["scan-new"]["exitCode"], 1);
    assert_eq!(reports["scan-spread"]["exitCode"], 1);
    assert_eq!(reports["scan-pattern"]["exitCode"], 1);
    assert_eq!(reports["scan-default"]["exitCode"], 1);
    assert_eq!(reports["scan-rest"]["exitCode"], 1);
    assert_eq!(reports["scan-scalar"]["exitCode"], 0);
    let invalid = incomplete_message(&reports["default-invalid"]);
    assert!(
        invalid.contains("binding ids in default-dynamic.mts"),
        "{invalid}"
    );
    assert_eq!(reports["known"]["exitCode"], 0);
    assert!(reports["known"]["report"]["rules"]
        .as_array()
        .unwrap()
        .is_empty());
    assert_eq!(reports["unknown"]["exitCode"], 1);
    assert!(reports["unknown"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .any(|finding| finding["target"] == "plan-evidence"
            && finding["message"]
                .as_str()
                .unwrap()
                .contains("plan scenario `other`")));
    let missing = reports["missing"]["report"]["rules"].as_array().unwrap();
    assert_eq!(missing.len(), 2);
    assert!(missing
        .iter()
        .all(|finding| finding["target"] == "plan-evidence"
            && finding["message"]
                .as_str()
                .unwrap()
                .contains("/* plan-scenario:")));
    let union = reports["union"]["report"]["rules"].as_array().unwrap();
    assert_eq!(union.len(), 2);
    assert!(union.iter().any(|finding| finding["message"]
        .as_str()
        .unwrap()
        .contains("plan scenario `gamma`")));
    assert!(union
        .iter()
        .any(|finding| finding["message"].as_str().unwrap().contains("leading")));
    for (name, file) in [
        ("computed", "computed-ids.mts"),
        ("mutated", "mutated-ids.mts"),
        ("reexport", "reexport-ids.mts"),
    ] {
        let message = incomplete_message(&reports[name]);
        assert!(message.contains(file), "{message}");
        assert!(
            message.contains("binding EXPLAIN_SCENARIO_IDS"),
            "{message}"
        );
        assert!(
            message.contains("not a static array of string literals"),
            "{message}"
        );
    }
    for name in [
        "spread",
        "default",
        "spread-chain",
        "spread-diamond",
        "spread-shadow",
        "spread-project",
        "spread-computed-at",
        "spread-wrapped-read",
        "spread-wrapped-member-read",
        "spread-wrapped-callee-read",
        "derived",
        "derived-import",
        "derived-callback-read",
        "inline-wrapped",
        "inline-bare",
        "inline-nested",
    ] {
        assert_eq!(reports[name]["exitCode"], 0, "{name}");
        assert!(reports[name]["report"]["incomplete"]
            .as_array()
            .is_none_or(|incomplete| incomplete.is_empty()));
    }
    let impure = incomplete_message(&reports["derived-impure"]);
    assert!(impure.contains("callback `(scale) =>"), "{impure}");
    assert!(impure.contains("suffix()"), "{impure}");
    assert!(impure.contains("it calls a function"), "{impure}");
    let inline_impure = incomplete_message(&reports["inline-impure"]);
    assert!(
        inline_impure.contains("callback `(name) => `${name}-${suffix()}``"),
        "{inline_impure}"
    );
    assert!(
        inline_impure.contains("it calls a function"),
        "{inline_impure}"
    );
    let unknown_spread = reports["spread-chain-unknown"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(unknown_spread.len(), 1, "{unknown_spread:?}");
    assert!(unknown_spread[0]["message"]
        .as_str()
        .unwrap()
        .contains("plan scenario `leaf-c`"));
    for (name, file, reason) in [
        (
            "spread-call",
            "spread-call-ids.mts",
            "every element must be",
        ),
        (
            "spread-cycle",
            "spread-cycle",
            "through a cycle of bindings",
        ),
        (
            "spread-unresolved",
            "spread-unresolved-ids.mts",
            "`./not-there.mts`, which does not resolve",
        ),
        (
            "spread-let",
            "spread-let-ids.mts",
            "not a const or an import",
        ),
        (
            "spread-computed-call",
            "spread-computed-call-ids.mts",
            "changed after its declaration",
        ),
        (
            "spread-computed-dynamic",
            "spread-computed-dynamic-ids.mts",
            "changed after its declaration",
        ),
        (
            "spread-wrapped-as",
            "spread-wrapped-as-ids.mts",
            "changed after its declaration",
        ),
        (
            "spread-wrapped-nonnull",
            "spread-wrapped-nonnull-ids.mts",
            "changed after its declaration",
        ),
        (
            "spread-wrapped-parentheses",
            "spread-wrapped-parentheses-ids.mts",
            "changed after its declaration",
        ),
        (
            "spread-wrapped-satisfies",
            "spread-wrapped-satisfies-ids.mts",
            "changed after its declaration",
        ),
        (
            "spread-wrapped-argument",
            "spread-wrapped-argument-ids.mts",
            "changed after its declaration",
        ),
        (
            "spread-wrapped-member-write",
            "spread-wrapped-member-write-ids.mts",
            "changed after its declaration",
        ),
        (
            "spread-wrapped-member-callee",
            "spread-wrapped-member-callee-ids.mts",
            "changed after its declaration",
        ),
        (
            "spread-wrapped-static-callee",
            "spread-wrapped-static-callee-ids.mts",
            "changed after its declaration",
        ),
        (
            "derived-mutated",
            "derived-mutated-ids.mts",
            "binding SOURCES",
        ),
        (
            "derived-callback-mutated",
            "derived-callback-mutated-ids.mts",
            "binding SOURCES",
        ),
    ] {
        let message = incomplete_message(&reports[name]);
        assert!(message.contains(file), "{message}");
        assert!(
            message.contains("not a static array of string literals"),
            "{message}"
        );
        assert!(message.contains(reason), "{message}");
    }
    let bad = incomplete_message(&reports["bad-id"]);
    assert!(bad.contains("bad id"), "{bad}");
    assert!(bad.contains("bad-id.mts"), "{bad}");
    assert!(bad.contains("EXPLAIN_SCENARIO_IDS"), "{bad}");
    assert!(incomplete_message(&reports["broken"]).contains("failed to parse broken.mts"));
    assert!(incomplete_message(&reports["missing-file"]).contains("cannot read not-there.mts"));
    let unproven = reports["unproven"]["report"]["rules"].as_array().unwrap();
    assert!(unproven.iter().any(|finding| finding["message"]
        .as_str()
        .unwrap()
        .contains("cannot be verified")));
    let both = reports["both"]["report"]["rules"].as_array().unwrap();
    assert_eq!(both.len(), 2, "{both:?}");
    assert!(both.iter().any(|finding| finding["message"]
        .as_str()
        .unwrap()
        .contains("embeddedScenarios")));
    assert!(both.iter().any(|finding| finding["message"]
        .as_str()
        .unwrap()
        .contains("scenarioManifests")));
    assert!(both
        .iter()
        .all(|finding| finding["target"] == "plan-evidence"));
    let shared = reports["shared"]["report"]["rules"].as_array().unwrap();
    assert_eq!(shared.len(), 2, "{shared:?}");
    assert!(shared.iter().any(|finding| finding["message"]
        .as_str()
        .unwrap()
        .contains("plan scenario `alpha`")));
    assert!(shared.iter().any(|finding| finding["message"]
        .as_str()
        .unwrap()
        .contains("plan scenario `beta`")));
}

pub(super) fn incomplete_message(report: &serde_json::Value) -> String {
    assert_eq!(report["exitCode"], 1);
    assert!(report["report"]["rules"].as_array().unwrap().is_empty());
    let incomplete = report["report"]["incomplete"].as_array().unwrap();
    assert_eq!(incomplete.len(), 1);
    assert_eq!(incomplete[0]["consumer"], RULE);
    incomplete[0]["message"].as_str().unwrap().to_owned()
}
