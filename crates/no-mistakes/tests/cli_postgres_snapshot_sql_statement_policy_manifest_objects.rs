use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};
use super::cli_postgres_snapshot_sql_statement_policy_manifest::{incomplete_message, RULE};

#[test]
fn scenario_manifests_resolve_object_values_flat() {
    let root = rules_path(RULE, "fixture", "scenario-manifest-objects");
    let clean = [
        "local-basic",
        "as-const-satisfies",
        "flat-depth-one",
        "spread-in-array",
        "import-relative",
        "import-alias-tsconfig",
        "import-default",
        "exported-alias-specifier",
        "exported-alias-const",
        "value-binding-arrays",
        "inline-object",
        "type-only-object",
        "sibling-copy-mutated",
        "scope-exclude",
        "scope-shapes",
        "scope-projects",
        "cached-object-spread",
        "array-alias-clean",
    ];
    let incomplete = [
        ("shadowed-object-const", "`Object` is shadowed"),
        ("shadowed-object-import", "`Object` is shadowed"),
        ("mutated-global-object", "`Object` or `Array` is modified"),
        ("mutated-global-array", "`Object` or `Array` is modified"),
        (
            "flat-arg-zero",
            "`.flat()` only supports no arguments or depth `1`",
        ),
        (
            "flat-arg-two",
            "`.flat()` only supports no arguments or depth `1`",
        ),
        (
            "flat-arg-infinity",
            "`.flat()` only supports no arguments or depth `1`",
        ),
        (
            "flat-arg-undefined",
            "`.flat()` only supports no arguments or depth `1`",
        ),
        (
            "flat-arg-extra",
            "`.flat()` only supports no arguments or depth `1`",
        ),
        (
            "missing-flat",
            "`Object.values(...)` must be followed by `.flat()`",
        ),
        ("optional-chaining", "optional chaining"),
        (
            "computed-flat-method",
            "every element must be a string literal",
        ),
        ("object-as-binding", "not a static array of string literals"),
        (
            "object-spread-directly",
            "not a static array of string literals",
        ),
        ("target-is-array", "not a static object of string arrays"),
        (
            "target-is-let",
            "references `MUTABLE_SHARDS`, which is not a const or an import",
        ),
        (
            "target-unresolved-import",
            "from `./does-not-exist.mts`, which does not resolve",
        ),
        ("target-reexport", "a re-export is not followed"),
        ("target-cycle", "through a cycle of bindings"),
        ("target-manifest-cycle", "through a cycle of bindings"),
        (
            "value-non-array-string",
            "property `feeds` is not a static array",
        ),
        (
            "value-dynamic-call",
            "property `broken` is not a static array",
        ),
        (
            "value-dynamic-element",
            "property `feeds` is not a static array",
        ),
        (
            "value-nested-array",
            "property `feeds` is not a static array",
        ),
        (
            "value-object-array-binding",
            "property `feeds` (`ROWS`) is not a static array",
        ),
        (
            "value-let-binding",
            "property `feeds` references `DYN_FEEDS`",
        ),
        ("prop-spread", "spread property `...OTHER` is not supported"),
        (
            "prop-computed-key",
            "computed property key `[KEY]` is not static",
        ),
        ("prop-getter", "property `feeds` is a method or accessor"),
        (
            "prop-duplicate-key",
            "duplicate property `feeds` is not supported",
        ),
        ("prop-proto", "property `__proto__` is not supported"),
        ("mutated-object-prop", "changed after its declaration"),
        ("mutated-destructured-prop", "changed after its declaration"),
        ("mutated-value-binding", "changed after its declaration"),
        ("mutated-object-escape", "changed after its declaration"),
        ("mutated-values-index", "changed after its declaration"),
        ("mutated-manifest-result", "changed after its declaration"),
        ("bad-scenario-id", "invalid scenario id `bad id`"),
        (
            "spread-invalid-flat-arg",
            "`.flat()` only supports no arguments or depth `1`",
        ),
        (
            "array-alias-missing",
            "it references `DYN`, which is not a const or an import",
        ),
        ("import-mutated-object", "changed after its declaration"),
        ("import-missing-export", "is not exported by this file"),
        ("import-let-export", "not a const declared in this file"),
        ("prop-import-mutated", "changed after its declaration"),
        (
            "prop-import-unresolved",
            "from `./missing-posts.mts`, which does not resolve",
        ),
        (
            "inline-object-invalid-prop",
            "property `bad` is not a static array",
        ),
        (
            "inline-object-spread-prop",
            "spread property `...OTHER` is not supported",
        ),
        (
            "prop-spread-object-rows",
            "property `feeds` is not a static array",
        ),
    ];
    let mut cases: Vec<(&str, _, _)> = clean
        .iter()
        .map(|&name| (name, root.clone(), root.join(format!("{name}.yml"))))
        .collect();
    cases.push((
        "local-unknown",
        root.clone(),
        root.join("local-unknown.yml"),
    ));
    cases.extend(
        incomplete
            .iter()
            .map(|&(name, _)| (name, root.clone(), root.join(format!("{name}.yml")))),
    );
    let reports = assert_saved_fixture_report(
        "postgres_sql_statement_policy_manifest_objects",
        &cases,
        &[],
        &[],
    );
    for name in clean {
        assert_eq!(reports[name]["exitCode"], 0, "{name}: {}", reports[name]);
        assert!(
            reports[name]["report"]["rules"]
                .as_array()
                .unwrap()
                .is_empty(),
            "{name}"
        );
        assert!(
            reports[name]["report"]["incomplete"]
                .as_array()
                .is_none_or(Vec::is_empty),
            "{name}"
        );
    }
    let unknown = reports["local-unknown"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(unknown.len(), 1, "{unknown:?}");
    assert!(unknown[0]["message"]
        .as_str()
        .unwrap()
        .contains("plan scenario `unlisted`"));
    for (name, expected) in incomplete {
        let message = incomplete_message(&reports[name]);
        assert!(
            message.contains(expected),
            "{name}: expected `{expected}` in `{message}`"
        );
    }
}

#[test]
fn importer_evidence_destructure_keeps_targets_trusted_for_sql_rule() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/importer-destructure");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--lock-timeout", "0", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join("case.yml"))
        .args(["--format", "json"])
        .output()
        .expect("run no-mistakes check");
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}\nstdout: {}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout),
    );
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse check json");
    assert_eq!(
        report,
        serde_json::json!({
            "advisories": [],
            "codebase": [],
            "integration": [],
            "queues": [],
            "react": [],
            "rules": [],
            "warnings": [],
        })
    );
}
