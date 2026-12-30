use super::{assert_saved_fixture_report, rules_path};

fn check_language(language: &str, method: &str, complexity: u32) {
    let root = rules_path("complexity", "fixture", language);
    let result = assert_saved_fixture_report(
        &format!("complexity_{language}"),
        &[
            ("scores", root.clone(), root.join(".no-mistakes.yml")),
            ("folder", root.clone(), root.join("decisions.yml")),
            ("baseline", root.clone(), root.join("baseline.yml")),
        ],
        &[],
        &[],
    );
    let findings = result["scores"]["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 2, "{result}");
    for (rule, score) in [("complexity", "complexity 3"), ("crap", "CRAP score 12.00")] {
        assert!(
            findings.iter().any(|row| {
                row["target"] == "classify"
                    && row["rule"] == rule
                    && row["message"].as_str().unwrap().contains(score)
            }),
            "{result}"
        );
    }
    let folder = result["folder"]["report"]["rules"].as_array().unwrap();
    assert!(
        folder.iter().any(|row| {
            row["target"] == method
                && row["message"].as_str().unwrap().contains(&format!(
                    "complexity {complexity} which exceeds threshold 1"
                ))
        }),
        "{result}"
    );
    assert_eq!(result["baseline"]["exitCode"], 0, "{result}");
}

#[test]
fn php_decisions_and_coverage() {
    check_language("php", "Service::route", 16);
}

#[test]
fn ruby_decisions_and_coverage() {
    check_language("ruby", "Billing::Plan::self.route", 24);
}

#[test]
fn php_hooks_and_closures_and_repeated_ruby_methods() {
    let root = rules_path("complexity", "fixture", "body-lines");
    assert_saved_fixture_report(
        "complexity_body_lines",
        &[("scores", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
}

#[test]
fn csharp_generated_headers_are_skipped_in_complexity() {
    let root = rules_path("complexity", "fixture", "csharp-generated");
    let result = assert_saved_fixture_report(
        "complexity_csharp_generated",
        &[
            ("scores", root.clone(), root.join(".no-mistakes.yml")),
            ("baseline", root.clone(), root.join("baseline.yml")),
        ],
        &[],
        &[],
    );
    let findings = result["scores"]["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{result}");
    assert_eq!(findings[0]["file"], "normal_with_string.cs");
    assert_eq!(findings[0]["target"], "NormalWithString::Marker");
    assert_eq!(result["baseline"]["exitCode"], 1, "{result}");
    let baseline = result["baseline"]["report"]["rules"].as_array().unwrap();
    assert_eq!(baseline.len(), 1, "{result}");
    assert_eq!(baseline[0]["file"], "baseline.json");
    assert_eq!(baseline[0]["line"], 4);
    assert_eq!(baseline[0]["target"], "stale-baseline");
    let message = baseline[0]["message"].as_str().unwrap();
    assert!(message.contains("GeneratedOk::Pick"), "{message}");
    assert!(message.contains("generated_ok.cs"), "{message}");
}

#[test]
fn complexity_headers_and_decorated_directives() {
    let root = rules_path("complexity", "fixture", "headers");
    let result = assert_saved_fixture_report(
        "complexity_headers",
        &[
            ("default", root.clone(), root.join(".no-mistakes.yml")),
            ("include", root.clone(), root.join("include.yml")),
        ],
        &[],
        &[],
    );
    for (case, generated) in [("default", 0), ("include", 11)] {
        let report = &result[case]["report"];
        assert_eq!(report["advisories"], serde_json::json!([]));
        let findings = report["rules"].as_array().unwrap();
        let count = |name: &str| {
            findings
                .iter()
                .filter(|row| {
                    row["target"]
                        .as_str()
                        .is_some_and(|target| target.ends_with(name))
                })
                .count()
        };
        assert_eq!(count("neighbor"), 11);
        assert_eq!(count("generated"), generated);
        assert_eq!(findings.len(), 11 + generated);
    }
}

#[test]
fn decoded_headers_and_declaration_directives() {
    let root = rules_path("complexity", "fixture", "declaration-headers");
    let bytes = std::fs::read(root.join("generated.cs")).unwrap();
    assert!(bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff]));
    let result = assert_saved_fixture_report(
        "complexity_declaration_headers",
        &[
            ("exclude", root.clone(), root.join(".no-mistakes.yml")),
            ("duplication", root.clone(), root.join("duplication.yml")),
            ("include", root.clone(), root.join("include.yml")),
        ],
        &[],
        &[],
    );
    for (case, included) in [("exclude", false), ("include", true)] {
        let report = &result[case]["report"];
        assert_eq!(report["advisories"], serde_json::json!([]));
        let findings = report["rules"].as_array().unwrap();
        for rule in ["complexity", "crap"] {
            let reported = |file: &str| {
                findings
                    .iter()
                    .any(|row| row["rule"] == rule && row["file"] == file)
            };
            assert_eq!(reported("generated.cs"), included, "{case} {rule}");
            assert!(reported("mixed.cs"), "{case} {rule}");
        }
        for file in ["docs.rs", "fields.ts"] {
            let targets = findings
                .iter()
                .filter(|row| row["file"] == file)
                .map(|row| row["target"].as_str().unwrap())
                .collect::<Vec<_>>();
            assert_eq!(targets.len(), 1, "{targets:?}");
            assert!(targets[0].ends_with("::neighbor"));
        }
    }
}

fn strip_source_lines(value: &serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Array(items) => {
            serde_json::Value::Array(items.iter().map(strip_source_lines).collect())
        }
        serde_json::Value::Object(map) => serde_json::Value::Object(
            map.iter()
                .filter(|(key, _)| key.as_str() != "sourceLine")
                .map(|(key, val)| (key.clone(), strip_source_lines(val)))
                .collect(),
        ),
        other => other.clone(),
    }
}

#[test]
fn utf16_csharp_disable_comments_match_utf8() {
    let base = rules_path("complexity", "fixture", "utf16-disable");
    let utf8 = base.join("utf8");
    let utf16le = base.join("utf16le");
    let utf16be = base.join("utf16be");
    let names = [
        "ComplexityFile.cs",
        "ComplexityLines.cs",
        "DupFile.cs",
        "DupLines.cs",
        "DupPeers.cs",
        "OtherRulesDisabled.cs",
        "ReliabilityDisabled.cs",
    ];
    for name in names {
        let u8_bytes = std::fs::read(utf8.join(name)).unwrap();
        assert!(std::str::from_utf8(&u8_bytes).is_ok(), "{name} utf8");
        assert!(!u8_bytes.starts_with(&[0xff, 0xfe]) && !u8_bytes.starts_with(&[0xfe, 0xff]));
        let le_bytes = std::fs::read(utf16le.join(name)).unwrap();
        assert!(le_bytes.starts_with(&[0xff, 0xfe]), "{name} utf16le BOM");
        let be_bytes = std::fs::read(utf16be.join(name)).unwrap();
        assert!(be_bytes.starts_with(&[0xfe, 0xff]), "{name} utf16be BOM");
    }
    let result = assert_saved_fixture_report(
        "complexity_duplication_utf16_disable",
        &[
            ("utf8", utf8.clone(), utf8.join(".no-mistakes.yml")),
            ("utf16le", utf16le.clone(), utf16le.join(".no-mistakes.yml")),
            ("utf16be", utf16be.clone(), utf16be.join(".no-mistakes.yml")),
            ("other_utf8", utf8.clone(), utf8.join("other-rules.yml")),
            (
                "other_utf16le",
                utf16le.clone(),
                utf16le.join("other-rules.yml"),
            ),
            (
                "other_utf16be",
                utf16be.clone(),
                utf16be.join("other-rules.yml"),
            ),
            (
                "reliability_utf16le",
                utf16le.clone(),
                utf16le.join("reliability-utf16.yml"),
            ),
            (
                "reliability_utf16be",
                utf16be.clone(),
                utf16be.join("reliability-utf16.yml"),
            ),
        ],
        &[],
        &["--include-suppressed"],
    );
    let expected = strip_source_lines(&result["utf8"]);
    assert_eq!(strip_source_lines(&result["utf16le"]), expected);
    assert_eq!(strip_source_lines(&result["utf16be"]), expected);
    let report = &result["utf8"]["report"];
    assert_eq!(report["advisories"], serde_json::json!([]));
    assert_eq!(report["rules"].as_array().unwrap().len(), 2);
    assert_eq!(report["suppressed"].as_array().unwrap().len(), 6);
    for case in [
        "other_utf8",
        "other_utf16le",
        "other_utf16be",
        "reliability_utf16le",
        "reliability_utf16be",
    ] {
        assert_eq!(result[case]["exitCode"], 0, "{case}: {}", result[case]);
        assert_eq!(result[case]["report"]["rules"], serde_json::json!([]));
        assert_eq!(result[case]["report"]["advisories"], serde_json::json!([]));
        assert_eq!(
            result[case]["report"]["suppressed"]
                .as_array()
                .unwrap()
                .len(),
            1,
            "{case}: {}",
            result[case]
        );
    }
}
