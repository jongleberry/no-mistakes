use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn postgres_csharp_npgsql_check_json_snapshot() {
    let root = rules_path("postgres-no-offset", "fixture", "csharp-npgsql");
    let report = assert_saved_fixture_report(
        "postgres_csharp_npgsql",
        &[("npgsql", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let report = &report["npgsql"]["report"];
    let mut findings = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| {
            (
                finding["rule"].as_str().unwrap(),
                finding["file"].as_str().unwrap(),
                finding["line"].as_u64().unwrap(),
            )
        })
        .collect::<Vec<_>>();
    findings.sort_unstable_by_key(|(_, file, line)| (*file, *line));
    let mut expected = vec![
        ("postgres-no-offset", "src/NullTransaction.cs", 5),
        ("postgres-explicit-columns", "src/Queries.cs", 13),
        ("postgres-bounded-statements", "src/Queries.cs", 16),
        ("postgres-no-offset", "src/Queries.cs", 19),
        (
            "postgres-no-transformed-uuid-predicates",
            "src/Queries.cs",
            23,
        ),
        ("postgres-no-offset", "src/Queries.cs", 32),
        ("postgres-no-offset", "src/Queries.cs", 37),
        ("postgres-no-offset", "src/Queries.cs", 60),
    ];
    expected.sort_unstable_by_key(|(_, file, line)| (*file, *line));
    assert_eq!(findings, expected);
    let incomplete = report["incomplete"].as_array().unwrap();
    assert_eq!(incomplete.len(), 4);
    assert!(incomplete.iter().any(|entry| {
        entry["consumer"] == "postgres-no-offset" && entry["file"] == "src/Invalid.cs"
    }));
    let advice = report["advisories"].as_array().unwrap();
    assert_eq!(advice.len(), 16);
    assert_eq!(advice[0]["rule"], "postgres-no-offset");
    assert_eq!(advice[0]["file"], "src/FactoryEvidence.cs");
    assert_eq!(advice[0]["line"], 12);
    let factory_lines = advice
        .iter()
        .filter(|entry| entry["file"] == "src/FactoryEvidence.cs")
        .map(|entry| entry["line"].as_u64().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(factory_lines, [12, 14, 16, 18, 20, 22, 24, 30, 33, 35, 36]);
}

#[test]
fn postgres_swift_postgresnio_check_json_snapshot() {
    let root = rules_path("postgres-no-offset", "fixture", "swift-postgresnio");
    let report = assert_saved_fixture_report(
        "postgres_swift_postgresnio",
        &[("postgresnio", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let report = &report["postgresnio"]["report"];
    let mut findings = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| {
            (
                finding["rule"].as_str().unwrap(),
                finding["file"].as_str().unwrap(),
                finding["line"].as_u64().unwrap(),
            )
        })
        .collect::<Vec<_>>();
    findings.sort_unstable_by_key(|(_, file, line)| (*file, *line));
    let mut expected = vec![
        ("postgres-explicit-columns", "Sources/Queries.swift", 11),
        ("postgres-bounded-statements", "Sources/Queries.swift", 12),
        ("postgres-no-offset", "Sources/Queries.swift", 17),
        ("postgres-no-offset", "Sources/Queries.swift", 24),
        (
            "postgres-no-transformed-uuid-predicates",
            "Sources/Queries.swift",
            26,
        ),
        ("postgres-no-offset", "Sources/Queries.swift", 33),
    ];
    expected.sort_unstable_by_key(|(_, file, line)| (*file, *line));
    assert_eq!(findings, expected);
    let incomplete = report["incomplete"].as_array().unwrap();
    assert_eq!(incomplete.len(), 4);
    assert!(incomplete.iter().any(|entry| {
        entry["consumer"] == "postgres-no-offset" && entry["file"] == "Sources/Invalid.swift"
    }));
    let advice = report["advisories"].as_array().unwrap();
    assert_eq!(advice.len(), 14);
    assert_eq!(advice[0]["rule"], "postgres-no-offset");
    assert_eq!(advice[0]["file"], "Sources/FactoryEvidence.swift");
    assert_eq!(advice[0]["line"], 11);
    let factory_lines = advice
        .iter()
        .filter(|entry| entry["file"] == "Sources/FactoryEvidence.swift")
        .map(|entry| entry["line"].as_u64().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(factory_lines, [11, 13, 15, 17, 22, 26, 28]);
}

#[test]
fn postgres_csharp_npgsql_construction_check_json_snapshot() {
    let root = rules_path(
        "postgres-no-offset",
        "fixture",
        "csharp-npgsql-construction",
    );
    let report = assert_saved_fixture_report(
        "postgres_csharp_npgsql_construction",
        &[("npgsql", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let report = &report["npgsql"]["report"];
    let findings = report["rules"].as_array().unwrap();
    let mut lines = findings
        .iter()
        .map(|finding| finding["line"].as_u64().unwrap())
        .collect::<Vec<_>>();
    lines.sort_unstable();
    assert_eq!(lines, [11, 17, 22, 28, 35, 39]);
    assert!(findings
        .iter()
        .all(|finding| finding["rule"] == "postgres-no-offset"
            && finding["file"] == "src/DriverConstruction.cs"));
    assert!(report["advisories"].as_array().unwrap().is_empty());
}

#[test]
fn postgres_csharp_npgsql_receiver_matrix_check_json_snapshot() {
    let root = rules_path(
        "postgres-no-offset",
        "fixture",
        "csharp-npgsql-receiver-matrix",
    );
    let report = assert_saved_fixture_report(
        "postgres_csharp_npgsql_receiver_matrix",
        &[("npgsql", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let report = &report["npgsql"]["report"];
    let findings = report["rules"].as_array().unwrap();
    let mut locations = findings
        .iter()
        .map(|finding| {
            (
                finding["file"].as_str().unwrap(),
                finding["line"].as_u64().unwrap(),
            )
        })
        .collect::<Vec<_>>();
    locations.sort_unstable();
    let matrix_lines = [14, 19, 24, 29, 34, 39, 44, 49, 55, 60, 65, 70]
        .into_iter()
        .map(|line| ("src/ReceiverMatrix.cs", line));
    let batch_lines = [11, 14]
        .into_iter()
        .map(|line| ("src/BatchReceivers.cs", line));
    let mut expected = matrix_lines.chain(batch_lines).collect::<Vec<_>>();
    expected.sort_unstable();
    assert_eq!(locations, expected);
    assert!(findings
        .iter()
        .all(|finding| finding["rule"] == "postgres-no-offset"));
    assert!(report["advisories"].as_array().unwrap().is_empty());
}

#[test]
fn postgres_swift_postgresnio_construction_check_json_snapshot() {
    let root = rules_path(
        "postgres-no-offset",
        "fixture",
        "swift-postgresnio-construction",
    );
    let report = assert_saved_fixture_report(
        "postgres_swift_postgresnio_construction",
        &[("postgresnio", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let report = &report["postgresnio"]["report"];
    let findings = report["rules"].as_array().unwrap();
    let mut lines = findings
        .iter()
        .map(|finding| finding["line"].as_u64().unwrap())
        .collect::<Vec<_>>();
    lines.sort_unstable();
    assert_eq!(lines, [9, 12, 16, 24, 27]);
    assert!(findings
        .iter()
        .all(|finding| finding["rule"] == "postgres-no-offset"
            && finding["file"] == "Sources/DriverConstruction.swift"));
    assert!(report["advisories"].as_array().unwrap().is_empty());
}

#[test]
fn postgres_native_bindings_check_json_snapshot() {
    let root = rules_path("postgres-no-offset", "fixture", "native-bindings");
    let report = assert_saved_fixture_report(
        "postgres_native_bindings",
        &[("native", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let report = &report["native"]["report"];
    assert_eq!(report["rules"].as_array().unwrap().len(), 3);
    assert_eq!(report["advisories"].as_array().unwrap().len(), 3);
}

#[test]
fn postgres_native_branches_check_json_snapshot() {
    let root = rules_path("postgres-no-offset", "fixture", "native-branches");
    let report = assert_saved_fixture_report(
        "postgres_native_branches",
        &[("branches", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let report = &report["branches"]["report"];
    assert_eq!(report["rules"].as_array().unwrap().len(), 31);
    assert_eq!(report["advisories"].as_array().unwrap().len(), 4);
}

/// `Named.cs` uses Npgsql's `@name` and `:name`; `Positional.cs` holds the same
/// statements with `$n` on the same lines. Both must give the same findings.
fn assert_named_parameters_match_positional(name: &str, rule: &str, expected: &[u64]) {
    let root = rules_path(rule, "fixture", "csharp-npgsql-parameters");
    let report = assert_saved_fixture_report(
        name,
        &[("npgsql", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let findings = report["npgsql"]["report"]["rules"].as_array().unwrap();
    for file in ["App/Named.cs", "App/Positional.cs"] {
        let mut lines = findings
            .iter()
            .filter(|finding| finding["file"] == file)
            .map(|finding| finding["line"].as_u64().unwrap())
            .collect::<Vec<_>>();
        lines.sort_unstable();
        assert_eq!(lines, expected, "{file}");
    }
    assert_eq!(findings.len(), expected.len() * 2);
}

#[test]
fn postgres_csharp_npgsql_parameters_bounded_check_json_snapshot() {
    assert_named_parameters_match_positional(
        "postgres_csharp_npgsql_parameters_bounded",
        "postgres-bounded-statements",
        &[43, 45, 47, 49, 52, 56, 83, 85, 89, 92],
    );
}

#[test]
fn postgres_csharp_npgsql_parameters_uuid_check_json_snapshot() {
    assert_named_parameters_match_positional(
        "postgres_csharp_npgsql_parameters_uuid",
        "postgres-no-transformed-uuid-predicates",
        &[19, 24],
    );
}
