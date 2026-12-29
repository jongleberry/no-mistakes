#[test]
fn baseline_ratchet_advisory_only_refresh_preserves_sql_entries() {
    let current = super::saved_fixture::materialize_path(&fixture("current"));
    let path = current.path().join(".no-mistakes/.baseline.json");
    let sql_entries = || {
        let document: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        document["entries"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|entry| {
                matches!(
                    entry["kind"].as_str(),
                    Some("unanalyzable" | "unproven-query")
                )
            })
            .cloned()
            .collect::<Vec<_>>()
    };
    let original = sql_entries();
    let config = "baseline-advisory-only.yml";
    let (_, report) = check(current.path(), &["--config", config]);
    let stale = report["baselineRatchet"]["stale"].as_array().unwrap();
    assert_eq!(stale.len(), 1, "{report}");
    assert_eq!(stale[0]["kind"], "advisory:no-empty-or-comments-only-files");
    let (status, refreshed) = check(current.path(), &["--config", config, "--write-baseline"]);
    assert_eq!(status, 1, "{refreshed}");
    assert_eq!(refreshed["baselineRatchet"]["baselineUpdated"], true);
    assert_eq!(refreshed["baselineRatchet"]["stale"], json!([]));
    assert!(!original.is_empty());
    assert_eq!(sql_entries(), original);
}

#[test]
fn baseline_ratchet_gates_shared_sql_gaps_and_preserves_definite_violations() {
    let (status, report) = check(&fixture("shared"), &[]);
    assert_eq!(status, 1, "{report}");
    let new = report["baselineRatchet"]["new"].as_array().unwrap();
    let sites: Vec<_> = new
        .iter()
        .map(|site| {
            (
                site["file"].as_str().unwrap(),
                site["line"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        sites,
        [
            ("db/migration.sql", 1),
            ("src/append.ts", 6),
            ("src/copy.ts", 5),
            ("src/locks.ts", 3),
            ("src/low-columns.ts", 4),
            ("src/low-uuid.ts", 4),
            ("src/queries.py", 4),
            ("src/queries.py", 5),
            ("src/queries.rs", 2),
            ("src/queries.rs", 3),
        ],
        "{report}"
    );
    let rules = report["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 1, "{report}");
    assert_eq!(rules[0]["rule"], "postgres-lock-ordering");
    assert_eq!(rules[0]["line"], 4);
    assert_eq!(report["advisories"], json!([]), "{report}");
    let exempted = report["baselineRatchet"]["exempted"].as_array().unwrap();
    assert_eq!(exempted.len(), 2, "{report}");
    assert_eq!(exempted[0]["file"], "src/queries.py");
    assert_eq!(exempted[0]["line"], 6);
    assert_eq!(exempted[1]["file"], "src/queries.rs");
    assert_eq!(exempted[1]["line"], 5);
}

#[test]
fn named_complexity_survives_formatting_after_refresh() {
    let workspace = super::saved_fixture::materialize_path(&fixture("complexity-format"));
    let root = workspace.path();
    // Refresh a baseline written before the rule used the qualified function name.
    let (status, refreshed) = check(root, &["--write-baseline"]);
    assert_eq!(status, 0, "{refreshed}");
    assert_eq!(refreshed["baselineRatchet"]["baselineUpdated"], true);

    let source = root.join("case.js");
    fs::copy(root.join("formatted.txt"), &source).unwrap();
    let (status, formatted) = check(root, &[]);
    assert_eq!(status, 0, "{formatted}");
    assert_eq!(
        formatted["baselineRatchet"]["counts"]["advisory:complexity"],
        json!({"baselined": 1, "exempted": 0, "new": 0, "stale": 0})
    );

    fs::copy(root.join("replaced.txt"), source).unwrap();
    let (status, replaced) = check(root, &[]);
    assert_eq!(status, 1, "{replaced}");
    assert_eq!(
        replaced["baselineRatchet"]["counts"]["advisory:complexity"],
        json!({"baselined": 0, "exempted": 0, "new": 1, "stale": 1})
    );
}

#[test]
fn complexity_advisory_distinguishes_replaced_first_anonymous_functions() {
    let workspace = super::saved_fixture::materialize_path(&fixture("complexity-anonymous"));
    let root = workspace.path();
    let (status, initial) = check(root, &["--write-baseline"]);
    assert_eq!(status, 0, "{initial}");

    for language in ["go", "py"] {
        fs::copy(
            root.join(format!("changed-{language}.txt")),
            root.join(format!("filter.{language}")),
        )
        .unwrap();
    }
    let (status, replaced) = check(root, &[]);
    assert_eq!(status, 1, "{replaced}");
    assert_eq!(
        replaced["baselineRatchet"]["counts"]["advisory:complexity"],
        json!({"baselined": 0, "exempted": 0, "new": 2, "stale": 2})
    );
}

#[test]
fn named_method_in_anonymous_class_survives_baseline_refresh() {
    let workspace = super::saved_fixture::materialize_path(&fixture("complexity-anonymous-method"));
    let root = workspace.path();
    let (status, refreshed) = check(root, &["--write-baseline"]);
    assert_eq!(status, 0, "{refreshed}");

    fs::copy(root.join("formatted.txt"), root.join("Outer.java")).unwrap();
    let (status, formatted) = check(root, &[]);
    assert_eq!(status, 0, "{formatted}");
    assert_eq!(
        formatted["baselineRatchet"]["counts"]["advisory:complexity"],
        json!({"baselined": 1, "exempted": 0, "new": 0, "stale": 0})
    );
}
