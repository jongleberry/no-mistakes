use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn lint_rule_enforcement_check_json_snapshot() {
    let root = rules_path("lint-rule-enforcement", "fixture", ".");
    let cases = [
        "oxlint",
        "environment",
        "globals-off",
        "biome",
        "legacy",
        "comments",
        "groups",
        "group-prefix",
        "group-blanket",
        "ordered",
        "outside",
        "disabled",
        "unsupported",
        "missing-extends",
        "eslint",
        "dynamic",
        "catchall",
        "typescript",
        "nested",
        "parent-extends",
        "repeated",
        "options-oxlint",
        "options-legacy",
        "options-flat",
    ]
    .map(|name| (name, root.clone(), root.join(format!("{name}.yml"))));
    let report = assert_saved_fixture_report("lint_rule_enforcement", &cases, &[], &[]);
    let files = |name: &str| {
        report[name]["report"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|finding| finding["file"].as_str().unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        files("oxlint"),
        [
            "src/bom.js",
            "src/fatal-directive.js",
            "src/file.js",
            "src/inline.js",
            "src/line.js",
            "src/next.js",
            "src/off.js",
            "src/oxlint-comma-hyphen.js",
            "src/oxlint-description.js",
            "src/oxlint-only.js",
            "src/oxlint-qualified.js",
            "src/oxlint-rule-list.js",
            "src/oxlint-whitespace.js",
            "src/warn.js"
        ]
    );
    let fatal = report["oxlint"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|finding| finding["file"] == "src/fatal-directive.js")
        .unwrap();
    assert_eq!(fatal["line"], 1);
    assert_eq!(fatal["target"], "no-var");
    assert!(fatal["message"]
        .as_str()
        .unwrap()
        .contains("lint directives could not be established"));
    for case in ["groups", "group-prefix"] {
        assert_eq!(files(case), ["groups/groups.ts"; 5]);
    }
    assert_eq!(files("group-blanket"), ["groups/groups.ts"; 2]);
    assert_eq!(files("ordered"), ["samples/off.js"]);
    for case in ["outside", "disabled", "unsupported"] {
        assert_eq!(files(case), ["samples/clean.js"]);
    }
    assert_eq!(files("legacy"), ["samples/off.js"]);
    assert_eq!(
        files("biome"),
        [
            "samples/file.ts",
            "samples/notes.ts",
            "samples/off.js",
            "samples/range.ts"
        ]
    );
    assert_eq!(
        files("comments"),
        [
            "samples/file.ts",
            "samples/notes.ts",
            "samples/notes.ts",
            "samples/notes.ts",
            "samples/notes.ts",
            "samples/range.ts",
            "samples/range.ts"
        ]
    );
    assert_eq!(files("eslint"), ["src/bom.js", "src/off.js"]);
    assert_eq!(files("dynamic"), ["src/clean.js"]);
    assert_eq!(files("missing-extends"), ["src/clean.js"]);
    assert_eq!(files("catchall"), ["src/extension.ts"]);
    assert_eq!(files("typescript"), ["src/clean.js"]);
    assert_eq!(files("nested"), ["configs/src/nested.js", "src/nested.js"]);
    assert!(files("parent-extends").is_empty());
    assert_eq!(files("repeated"), ["src/off.js"]);
    // Options on another rule leave `no-var` proven.
    for case in ["options-legacy", "options-flat"] {
        assert_eq!(files(case), ["options/src/warned.js"]);
    }
    // Options on the required rule itself do not, also when a later override
    // sets only its severity.
    assert_eq!(
        files("options-oxlint"),
        [
            "options/src/clean.js",
            "options/src/later.js",
            "options/src/warned.js",
            "options/src/warned.js"
        ]
    );
}

#[test]
fn oxlint_override_exclusions_leave_unrelated_rules_proven() {
    let root = rules_path("lint-rule-enforcement", "exclude-files", ".");
    let glob = rules_path("lint-rule-enforcement", "unsupported-glob", ".");
    let report = assert_saved_fixture_report(
        "oxlint_override_exclusions",
        &[
            ("unrelated", root.clone(), root.join(".no-mistakes.yml")),
            (
                "unsupported_glob",
                glob.clone(),
                glob.join(".no-mistakes.yml"),
            ),
            ("route_group", glob.clone(), glob.join("routes.yml")),
            ("malformed", glob.clone(), glob.join("malformed.yml")),
            ("affected", root.clone(), root.join("affected.yml")),
        ],
        &[],
        &[],
    );
    assert_eq!(report["unrelated"]["exitCode"], 0);
    let findings = report["affected"]["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0]["target"], "no-eval");
}
