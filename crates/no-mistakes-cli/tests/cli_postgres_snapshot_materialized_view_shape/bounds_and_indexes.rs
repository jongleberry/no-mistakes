#[test]
fn materialized_view_bounds_do_not_borrow_keys_or_allowances_across_view_collisions() {
    let checked = report("collision", "collision.yml");
    assert_eq!(
        targets(&checked),
        BTreeSet::from([
            "materialized-view:bad_collision",
            "materialized-view:bad_qualified_view",
        ])
    );
}

#[test]
fn materialized_view_missing_index_data_requires_one_catalog_regeneration_finding() {
    let checked = report("legacy-index-data", "advisory.yml");
    let findings = checked["advisories"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{checked}");
    assert!(findings[0]["target"].is_null(), "{checked}");
    let message = findings[0]["message"].as_str().unwrap();
    assert!(message.contains("catalog lacks materialized-view index data"));
    assert!(message.contains("no-mistakes postgres catalog --coverage complete"));
    assert!(!message.contains("missing a usable"));
    let explicit = report("empty-index-data", "advisory.yml");
    let findings = explicit["advisories"].as_array().unwrap();
    assert_eq!(findings.len(), 5, "{explicit}");
    assert!(findings.iter().any(|finding| {
        finding["rule"] == "unused-allow-entry" && finding["target"] == "countries"
    }));
    for name in ["summary_one", "summary_two"] {
        assert_eq!(
            findings
                .iter()
                .filter(|finding| { finding["target"] == format!("materialized-view:{name}") })
                .count(),
            2,
            "{explicit}"
        );
    }
}

#[test]
fn materialized_view_unbounded_reads_retain_each_referenced_view_path() {
    let checked = report("view-read-path", "advisory.yml");
    let findings = checked["advisories"].as_array().unwrap();
    assert_eq!(findings.len(), 5, "{checked}");
    assert!(findings.iter().any(|finding| {
        finding["rule"] == "unused-allow-entry" && finding["target"] == "countries"
    }));
    for (target, expected) in [
        (
            "nested_chain",
            "records via view wrapper_view -> view some_view;",
        ),
        ("direct_read", "records;"),
        ("both_reads", "records;"),
        ("both_reads", "records via view some_view;"),
    ] {
        assert!(
            findings.iter().any(|finding| {
                finding["target"] == format!("materialized-view:{target}")
                    && finding["message"].as_str().unwrap().contains(expected)
            }),
            "{target}: {checked}"
        );
    }
    assert!(!targets(&checked).contains("materialized-view:bounded_direct"));
    assert!(!targets(&checked).contains("materialized-view:nested_read"));
}

#[test]
fn materialized_view_lookup_windows_preserve_unbounded_controls() {
    let checked = report("lookup-windows", "advisory.yml");
    let schema: Value = serde_json::from_str(include_str!(
        "../../../../test-cases/rules/postgres-materialized-view-shape/fixture/lookup-windows/schema.json"
    )).unwrap();
    let expected: BTreeSet<_> = schema["views"]
        .as_object()
        .unwrap()
        .keys()
        .filter(|name| name.starts_with("bad_"))
        .map(|name| format!("materialized-view:{name}"))
        .collect();
    let actual: BTreeSet<_> = checked["advisories"].as_array().unwrap().iter()
        .filter(|finding| finding["rule"] == RULE)
        .filter_map(|finding| finding["target"].as_str().map(str::to_owned))
        .collect();
    assert_eq!(actual, expected, "{checked}");
    let off = run("lookup-windows", "off.yml");
    let empty = run("lookup-windows", "empty.yml");
    assert!(off.status.success());
    assert_eq!(off.stdout, empty.stdout);
}
