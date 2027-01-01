use super::super::check_json_snapshot::assert_saved_fixture_report;
use super::rule;

#[test]
fn query_reached_per_item_recursion_check_json_snapshot() {
    let dir = "query-reached-per-item/recursion";
    let result = assert_saved_fixture_report(
        "query_reached_per_item_recursion",
        &[
            rule("off", dir, "off.yml"),
            rule("on", dir, "on.yml"),
            rule("exempt_cursor", dir, "on-exempt-cursor.yml"),
            rule("advise", dir, "advise.yml"),
            rule("ignore", dir, "ignore.yml"),
        ],
        &[],
        &[],
    );
    let off_rules = result["off"]["report"]["rules"].as_array().unwrap();
    assert_eq!(off_rules.len(), 1);
    assert_eq!(off_rules[0]["file"], "src/direct.mts");
    assert_eq!(off_rules[0]["line"], 4);
    let exempt = result["exempt_cursor"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert!(exempt.iter().all(|finding| !matches!(
        finding["file"].as_str(),
        Some("src/paging.mts" | "src/db.mts")
    )));
}

#[test]
fn recursion_proofs_cover_every_site_and_sink() {
    let dir = "query-reached-per-item/recursion-review";
    let result = assert_saved_fixture_report(
        "query_reached_per_item_recursion_proofs",
        &[
            rule("filtered", dir, "filtered.yml"),
            rule("checked", dir, "on-exempt-cursor.yml"),
            rule("ignore", dir, "ignore.yml"),
        ],
        &[],
        &[],
    );
    let names = |label: &str, uncertain: bool| {
        result[label]["report"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["target"].is_null() == uncertain)
            .map(|r| r["import"].as_str().unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(names("filtered", true), ["stepB"]);
    assert_eq!(
        names("checked", false),
        ["crawl", "sibling", "plainA", "plainB"]
    );
    assert_eq!(
        names("checked", true),
        [
            "binary",
            "callbackReturn",
            "elseIf",
            "fn",
            "invoke",
            "member",
            "nested",
            "overwritten",
            "partial",
            "property",
            "reassigned",
            "sibling",
            "dispatch",
            "dispatch",
            "guardedA",
            "guardedB",
            "nestedExit",
            "next",
            "selected",
            "allKnown",
            "alternate",
            "alternate",
            "callback",
            "cases",
            "coerced",
            "conditional",
            "conjunction",
            "disjunction",
            "fn",
            "invoke",
            "mixed",
            "mutated",
            "shared",
            "shared",
            "template",
            "stepB",
            "stepA",
            "extra",
            "indirect",
            "missing",
            "moving"
        ]
    );
    assert_eq!(names("ignore", false), names("checked", false));
    assert!(names("ignore", true).is_empty());
}

#[test]
fn recursion_requires_unconditional_calls_and_queries() {
    let dir = "query-reached-per-item/recursion-conditions";
    let result = assert_saved_fixture_report(
        "query_reached_per_item_recursion_conditions",
        &[
            rule("checked", dir, "on.yml"),
            rule("ignore", dir, "ignore.yml"),
        ],
        &[],
        &[],
    );
    let calls = |label: &str, uncertain: bool| {
        result[label]["report"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["target"].is_null() == uncertain)
            .map(|r| r["import"].as_str().unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        calls("checked", true),
        [
            "assignAnd",
            "assignNullish",
            "assignOr",
            "destructured",
            "forIn",
            "forOf",
            "initializer",
            "parameter",
            "accessorField",
            "asyncGenerator",
            "earlyReturn",
            "fallthrough",
            "field",
            "finallyExit",
            "generator",
            "labelledBreak",
            "labelledContinue",
            "staticBlock",
            "unusedExpression",
            "conditionalHelper",
            "insideHelper",
            "mutualA",
            "mutualB",
            "next",
            "caught",
            "choice",
            "coalesce",
            "conditionalBeforeExit",
            "conjunction",
            "defaultArray",
            "defaultAssignment",
            "defaultBinding",
            "defaultOnly",
            "defaultParam",
            "disjunction",
            "loop",
            "optional",
            "ternary",
            "tryBody",
            "visit"
        ]
    );
    // Both loops have per-item queries independent of the recursion option.
    for label in ["checked", "ignore"] {
        assert_eq!(
            calls(label, false),
            ["read", "staticRead", "mixed", "plainHelper", "read"]
        );
    }
    assert!(calls("ignore", true).is_empty());
}

#[test]
fn recursion_searches_unconditional_routes_before_selecting_a_trace() {
    let dir = "query-reached-per-item/recursion-routes";
    let result = assert_saved_fixture_report(
        "query_reached_per_item_recursion_routes",
        &[
            rule("report", dir, "report.yml"),
            rule("ignore", dir, "ignore.yml"),
        ],
        &[],
        &[],
    );
    for label in ["report", "ignore"] {
        let targets: Vec<_> = result[label]["report"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["target"].as_str().unwrap())
            .collect();
        assert_eq!(
            targets,
            [
                "postgres: parallel → parallel → helper → read",
                "postgres: shortcut → shortcut → wrapper → helper → read",
                "postgres: tie → tie → wrapper → helper → read",
            ]
        );
    }
}

#[test]
fn recursion_missing_edges_and_numeric_entries() {
    let dir = "query-reached-per-item/recursion-gaps";
    let result = assert_saved_fixture_report(
        "query_reached_per_item_recursion_gaps",
        &[
            rule("missing", dir, ".no-mistakes.yml"),
            rule("advice", dir, "advise.yml"),
            rule("guards", dir, "guards.yml"),
            rule("ignore", dir, "ignore.yml"),
            rule("counters", dir, "counters.yml"),
        ],
        &[],
        &[],
    );
    let findings = |key: &str| result[key]["report"]["rules"].as_array().unwrap();
    assert_eq!(findings("missing").len(), 1);
    assert_eq!(findings("missing")[0]["import"], "resume");
    assert!(findings("ignore").is_empty());
    assert_eq!(
        result["advice"]["report"]["advisories"][0]["import"],
        "resume"
    );
    let guards = findings("guards");
    assert_eq!(guards.len(), 5);
    for finding in guards {
        let proven = matches!(finding["import"].as_str(), Some("climb" | "descend"));
        assert_eq!(finding["target"].is_string(), proven, "{finding}");
    }
    let counters = findings("counters");
    assert_eq!(counters.len(), 3);
    for (finding, (import, proven)) in
        counters
            .iter()
            .zip([("defaulted", false), ("repeat", true), ("unknown", false)])
    {
        assert_eq!(finding["import"], import);
        assert_eq!(
            !finding["message"]
                .as_str()
                .unwrap()
                .contains("unanalyzable"),
            proven
        );
    }
}

#[test]
fn recursion_missing_edges_and_numeric_entries_with_escaped_functions() {
    let dir = "query-reached-per-item/recursion-gaps";
    let result = assert_saved_fixture_report(
        "query_reached_per_item_recursion_values",
        &[rule("values", dir, "values.yml")],
        &[],
        &[],
    );
    let findings = result["values"]["report"]["rules"].as_array().unwrap();
    let mut names: Vec<_> = findings
        .iter()
        .map(|finding| finding["import"].as_str().unwrap())
        .collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "argument",
            "arrayValue",
            "assigned",
            "failedCaller",
            "forwarded",
            "jsxProp",
            "lostCaller",
            "objectValue",
            "qualified",
            "timer"
        ]
    );
    assert!(findings.iter().all(|finding| finding["message"]
        .as_str()
        .unwrap()
        .contains("unanalyzable")));
}
