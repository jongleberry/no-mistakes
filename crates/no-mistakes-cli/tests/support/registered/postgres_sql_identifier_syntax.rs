use std::collections::BTreeSet;
use std::path::PathBuf;

mod cov_p2_callback_tests;
mod freeze_phase2;
mod low_max_bind_parity;
mod metadata;
mod producer_consumer;
mod runtime_span;
mod typed_computed_parameter;
mod typed_transport_policy;

fn opaque_escape_fixture() -> PathBuf {
    no_mistakes_core::test_support::rule_fixture_root("postgres-no-offset")
        .join("opaque-escape-sites")
}

#[test]
fn opaque_escapes_anchor_to_calls_without_losing_reference_identity() {
    let root = opaque_escape_fixture();
    let options = serde_json::json!({
        "root": root,
        "config": root.join(".no-mistakes-low.yml"),
        "includeSqlVerdicts": true
    });
    let report: serde_json::Value = no_mistakes_core::test_support::without_hygiene_advisory_json(
        serde_json::from_str(&no_mistakes_core::test_support::check_json(options).unwrap())
            .unwrap(),
    );
    assert!(report["rules"].as_array().unwrap().is_empty(), "{report}");
    let rows = report["advisories"].as_array().unwrap();
    let source = std::fs::read_to_string(root.join("src/query.mts")).unwrap();
    let mut expected = 0;
    for (index, line) in source.lines().enumerate() {
        let wanted = if line.contains("// TWO:") {
            2
        } else {
            usize::from(line.contains("// ONE:"))
        };
        expected += wanted;
        let count = rows.iter().filter(|row| row["line"] == index + 1).count();
        assert_eq!(count, wanted, "line {}: {report}", index + 1);
    }
    assert_eq!(rows.len(), expected);

    let invocation = source.find("helper( // TWO:").unwrap();
    let reference_span = |name: &str| {
        let needle = format!("\n    {name},");
        let start = invocation + source[invocation..].find(&needle).unwrap() + 5;
        (start as u32, (start + name.len()) as u32)
    };
    let expected_spans = [reference_span("query"), reference_span("options")]
        .into_iter()
        .collect::<BTreeSet<_>>();
    let last_operand = expected_spans.iter().map(|(_, end)| *end).max().unwrap();
    let actual_spans = report["sqlVerdicts"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| {
            row["file"] == "src/query.mts"
                && row["rule"] == "postgres-no-offset"
                && row["status"] == "abstain"
        })
        .map(|row| {
            (
                row["span"][0].as_u64().unwrap() as u32,
                row["span"][1].as_u64().unwrap() as u32,
            )
        })
        .filter(|(start, _)| *start >= invocation as u32 && *start <= last_operand)
        .collect::<BTreeSet<_>>();
    assert_eq!(actual_spans, expected_spans, "{report}");
}

#[test]
fn mixed_low_max_profiles_keep_application_specific_display_locations() {
    let root = opaque_escape_fixture();
    let run = |config: &str| {
        let options = serde_json::json!({
            "root": root,
            "config": root.join(config)
        });
        no_mistakes_core::test_support::without_hygiene_advisory_json(
            serde_json::from_str::<serde_json::Value>(
                &no_mistakes_core::test_support::check_json(options).unwrap(),
            )
            .unwrap(),
        )
    };
    let mixed = run(".no-mistakes-mixed.yml");
    let baseline = run(".no-mistakes-max-only.yml");
    let rows = mixed["advisories"].as_array().unwrap();
    let low = rows
        .iter()
        .filter(|row| row["message"].as_str().unwrap().contains("low-helper"))
        .map(|row| row["line"].as_u64().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(low, vec![3, 7], "{mixed}");
    let max = rows
        .iter()
        .filter(|row| row["message"].as_str().unwrap().contains("max-helper"))
        .map(|row| (row["file"].clone(), row["line"].clone()))
        .collect::<Vec<_>>();
    let expected = baseline["advisories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| (row["file"].clone(), row["line"].clone()))
        .collect::<Vec<_>>();
    assert!(!max.is_empty(), "{mixed}");
    assert_eq!(
        max, expected,
        "mixed low preparation must preserve max locations"
    );
}

#[test]
fn all_three_low_policies_accept_binds_and_keep_actual_dynamic_advice() {
    let root = no_mistakes_core::test_support::rule_fixture_root("postgres-no-offset")
        .join("template-binds-low");
    let options = serde_json::json!({
        "root": root,
        "config": root.join(".no-mistakes-low.yml")
    });
    let report: serde_json::Value =
        serde_json::from_str(&no_mistakes_core::test_support::check_json(options).unwrap())
            .unwrap();
    let advisories = report["advisories"].as_array().unwrap();
    assert!(
        advisories.iter().all(|row| row["file"] != "src/binds.mts"),
        "{report}"
    );
    for rule in [
        "postgres-no-offset",
        "postgres-no-unbounded-sql-identifier",
        "postgres-no-mutable-sql-registry",
    ] {
        assert!(
            advisories
                .iter()
                .any(|row| row["rule"] == rule && row["file"] == "src/unknown.mts"),
            "{report}"
        );
    }
    let findings = report["rules"].as_array().unwrap();
    let source = std::fs::read_to_string(root.join("src/binds.mts")).unwrap();
    let expected = source
        .lines()
        .enumerate()
        .filter_map(|(index, line)| line.contains("// offset:").then_some(index + 1))
        .collect::<Vec<_>>();
    assert_eq!(findings.len(), expected.len(), "{report}");
    for (finding, line) in findings.iter().zip(expected) {
        assert_eq!(finding["rule"], "postgres-no-offset");
        assert_eq!(finding["line"], line);
    }
}

#[test]
fn low_transport_shapes_preserve_unknowns_and_ignore_unrelated_writes() {
    let root = no_mistakes_core::test_support::rule_fixture_root("postgres-no-offset")
        .join("low-transport-shapes");
    let mut expected = BTreeSet::new();
    for name in [
        "callbacks.mts",
        "mutations.ts",
        "parameters.mts",
        "aliases.mts",
        "tags.mts",
    ] {
        let file = format!("src/{name}");
        let source = std::fs::read_to_string(root.join(&file)).unwrap();
        expected.extend(source.lines().enumerate().filter_map(|(index, line)| {
            if line.contains("// ADVISE_NEXT") {
                Some((file.clone(), index + 2))
            } else {
                line.contains("// ADVISE")
                    .then_some((file.clone(), index + 1))
            }
        }));
    }
    let options = serde_json::json!({
        "root": root,
        "config": root.join(".no-mistakes-low.yml")
    });
    let report: serde_json::Value =
        serde_json::from_str(&no_mistakes_core::test_support::check_json(options).unwrap())
            .unwrap();
    assert!(report["rules"].as_array().unwrap().is_empty(), "{report}");
    assert!(
        report["warnings"].as_array().unwrap().is_empty(),
        "{report}"
    );
    for rule in [
        "postgres-no-offset",
        "postgres-no-unbounded-sql-identifier",
        "postgres-no-mutable-sql-registry",
    ] {
        let actual = report["advisories"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|row| row["rule"] == rule)
            .map(|row| {
                (
                    row["file"].as_str().unwrap().to_string(),
                    row["line"].as_u64().unwrap() as usize,
                )
            })
            .collect::<BTreeSet<_>>();
        assert_eq!(actual, expected, "{rule}: {report}");
    }
}
