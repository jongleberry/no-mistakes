use super::{assert_saved_fixture_report, rules_path};

fn check_language(language: &str) -> Vec<String> {
    let root = rules_path("complexity", "fixture", language);
    let result = assert_saved_fixture_report(
        &format!("complexity_{language}"),
        &[
            ("both", root.clone(), root.join(".no-mistakes.yml")),
            ("baseline", root.clone(), root.join("baseline.yml")),
            ("decisions", root.clone(), root.join("decisions.yml")),
        ],
        &[],
        &[],
    );
    let findings = result["both"]["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 2, "{findings:?}");
    for rule in ["complexity", "crap"] {
        assert!(findings
            .iter()
            .any(|row| row["rule"] == rule
                && row["message"].as_str().unwrap().contains("Pricing::fee")));
    }
    assert_eq!(result["baseline"]["exitCode"], 0);
    result["decisions"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["message"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn java_constructor_switch_and_nested_lambda() {
    let messages = check_language("java");
    assert_eq!(messages.len(), 3, "{messages:?}");
    for expected in [
        "Case::Case` has cyclomatic complexity 2",
        "Case::price` has cyclomatic complexity 4",
        "Case::price::<closure>` has cyclomatic complexity 2",
    ] {
        assert!(
            messages.iter().any(|text| text.contains(expected)),
            "{messages:?}"
        );
    }
}

#[test]
fn kotlin_when_elvis_and_separate_callable_scopes() {
    let messages = check_language("kotlin");
    assert_eq!(messages.len(), 10, "{messages:?}");
    for expected in [
        "Case::price` has cyclomatic complexity 5",
        "Case::price::<closure>` has cyclomatic complexity 2",
        "Compact::fee` has cyclomatic complexity 2",
        "syntax error",
        "make` has cyclomatic complexity 2",
        "Flag::constructor` has cyclomatic complexity 2",
        "Price::init` has cyclomatic complexity 2",
        "Price::constructor` has cyclomatic complexity 2",
        "Price::surcharge::getter` has cyclomatic complexity 2",
        "Price::Companion::small` has cyclomatic complexity 2",
    ] {
        assert!(
            messages.iter().any(|text| text.contains(expected)),
            "{messages:?}"
        );
    }
}

#[test]
fn kotlin_context_parameters_preserve_function_bodies() {
    let root = rules_path("complexity", "fixture", "kotlin-context");
    super::super::check_json_snapshot::assert_saved_fixture(
        "complexity_kotlin_context",
        &[("both", root.clone(), root.join(".no-mistakes.yml"))],
    );
}
