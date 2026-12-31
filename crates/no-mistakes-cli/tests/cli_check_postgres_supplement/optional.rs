use super::super::check_json_snapshot;
use super::fixture;

#[test]
fn postgres_supplement_missing_file_check_json_snapshot() {
    let root = fixture().parent().unwrap().join("optional-file");
    let cases = [
        "missing",
        "static",
        "bounded",
        "project",
        "project-static",
        "mixed",
        "mixed-static",
        "writes",
        "writes-static",
        "strict-writes",
        "counts",
        "counts-static",
        "trigger",
        "trigger-static",
        "no-trigger",
        "columns",
        "descendants",
        "descendants-static",
        "binding",
        "binding-static",
        "shared",
        "shared-static",
        "history",
        "history-static",
        "separate",
        "separate-static",
        "local-gap",
        "old",
        "invalid",
        "unmatched",
        "only",
    ]
    .map(|name| (name, root.clone(), root.join(format!("{name}.yml"))));
    let reports = check_json_snapshot::assert_saved_fixture_report(
        "postgres_missing_supplement",
        &cases,
        &[],
        &[],
    );
    for (name, control) in [
        ("missing", "static"),
        ("project", "project-static"),
        ("mixed", "mixed-static"),
        ("writes", "writes-static"),
        ("counts", "counts-static"),
        ("descendants", "descendants-static"),
        ("binding", "binding-static"),
        ("shared", "shared-static"),
        ("history", "history-static"),
        ("trigger", "trigger-static"),
    ] {
        assert_eq!(reports[name]["exitCode"], 1, "{name}");
        assert_eq!(
            reports[name]["report"]["rules"], reports[control]["report"]["rules"],
            "{name}"
        );
        let warnings = reports[name]["report"]["warnings"].as_array().unwrap();
        assert_eq!(
            warnings
                .iter()
                .filter(|warning| warning.as_str().unwrap().contains("absent.json"))
                .count(),
            1
        );
    }
    assert_eq!(
        reports["writes"]["report"]["rules"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert_eq!(
        reports["writes"]["report"]["warnings"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    for (name, expected) in [
        ("descendants", 7),
        ("binding", 15),
        ("shared", 5),
        ("history", 2),
        ("separate", 0),
        ("separate-static", 0),
        ("local-gap", 1),
        ("counts", 3),
        ("trigger", 1),
        ("no-trigger", 0),
        ("columns", 1),
        ("strict-writes", 2),
    ] {
        assert_eq!(
            reports[name]["report"]["rules"].as_array().unwrap().len(),
            expected,
            "{name}"
        );
    }
    assert_eq!(reports["bounded"]["exitCode"], 0);
    for name in ["old", "invalid", "unmatched"] {
        assert_eq!(reports[name]["exitCode"], 2, "{name}");
    }
    assert_eq!(reports["only"]["exitCode"], 1);
}

#[test]
fn django_schema_replay_check_json_snapshot() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/django-replay");
    let cases = [
        ".no-mistakes",
        "plain",
        "implicit",
        "lines",
        "opaque",
        "mixed",
        "ordered",
        "bad-type",
        "empty",
        "duplicate",
    ]
    .map(|name| (name, root.clone(), root.join(format!("{name}.yml"))));
    let reports =
        check_json_snapshot::assert_saved_fixture_report("django_schema_replay", &cases, &[], &[]);
    for name in ["bad-type", "empty", "duplicate"] {
        assert_eq!(reports[name]["exitCode"], 2, "{name}");
    }
    let findings = &reports["lines"]["report"]["rules"];
    assert_eq!(findings.as_array().unwrap().len(), 1);
    assert_eq!(findings[0]["line"], 8);
    assert_eq!(findings[0]["target"], "shop_node.parent_id");
    for name in ["opaque", "mixed"] {
        let report = &reports[name]["report"];
        assert!(
            report["warnings"]
                .to_string()
                .contains("incomplete Django schema evidence"),
            "{report}"
        );
        assert_eq!(report["rules"], serde_json::json!([]));
    }
    assert_eq!(
        reports["ordered"]["report"]["rules"],
        reports["implicit"]["report"]["rules"]
    );
    assert_eq!(
        reports["implicit"]["report"]["rules"][0]["target"],
        "shop_item.owner_id"
    );
    assert_eq!(
        reports["plain"]["report"],
        reports[".no-mistakes"]["report"]
    );
}
